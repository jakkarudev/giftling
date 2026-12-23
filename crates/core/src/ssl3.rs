//! The server half of SSL 3.0 with RC4, the only encryption a DS game knows.
//!
//! It is broken by today's standards and must never protect anything that matters: here it only carries a public
//! gift file across the user's own network, because the DS refuses to talk any other way.
use crate::cert::ServerIdentity;
use md5::{Digest, Md5};
use rand::Rng;
use rc4::{KeyInit, Rc4, StreamCipher};
use rsa::Pkcs1v15Encrypt;
use sha1::Sha1;
use std::io;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const CHANGE_CIPHER: u8 = 20;
const ALERT: u8 = 21;
const HANDSHAKE: u8 = 22;
const DATA: u8 = 23;
const MAX_RECORD: usize = 16384;

fn bad(why: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.into())
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hash {
    Md5,
    Sha1,
}

impl Hash {
    fn run(self, parts: &[&[u8]]) -> Vec<u8> {
        fn go<D: Digest>(parts: &[&[u8]]) -> Vec<u8> {
            let mut d = D::new();
            parts.iter().for_each(|p| d.update(p));
            d.finalize().to_vec()
        }
        match self {
            Hash::Md5 => go::<Md5>(parts),
            Hash::Sha1 => go::<Sha1>(parts),
        }
    }
    fn size(self) -> usize {
        if self == Hash::Md5 { 16 } else { 20 }
    }
    /// SSL 3.0's two paddings, sized per hash.
    fn pads(self) -> (Vec<u8>, Vec<u8>) {
        let n = if self == Hash::Md5 { 48 } else { 40 };
        (vec![0x36; n], vec![0x5C; n])
    }
}

/// SSL 3.0's key stretching: MD5(secret + SHA1("A" + secret + seed)), then "BB", "CCC"...
fn derive(secret: &[u8], seed: &[&[u8]], len: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for round in 0u8.. {
        if out.len() >= len {
            break;
        }
        let label = vec![b'A' + round; round as usize + 1];
        let mut parts: Vec<&[u8]> = vec![&label, secret];
        parts.extend(seed);
        let inner = Hash::Sha1.run(&parts);
        out.extend(Hash::Md5.run(&[secret, &inner]));
    }
    out.truncate(len);
    out
}

fn finished(messages: &[u8], sender: &[u8], master: &[u8]) -> Vec<u8> {
    [Hash::Md5, Hash::Sha1]
        .into_iter()
        .flat_map(|h| {
            let (pad1, pad2) = h.pads();
            let inner = h.run(&[messages, sender, master, &pad1]);
            h.run(&[master, &pad2, &inner])
        })
        .collect()
}

fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// One direction of an encrypted connection.
struct Channel {
    hash: Hash,
    mac_key: Vec<u8>,
    rc4: Rc4,
    sequence: u64,
}

impl Channel {
    fn mac(&mut self, kind: u8, data: &[u8]) -> Vec<u8> {
        let (pad1, pad2) = self.hash.pads();
        let sequence = self.sequence.to_be_bytes();
        self.sequence += 1;
        let len = (data.len() as u16).to_be_bytes();
        let inner = self.hash.run(&[&self.mac_key, &pad1, &sequence, &[kind], &len, data]);
        self.hash.run(&[&self.mac_key, &pad2, &inner])
    }
    fn seal(&mut self, kind: u8, data: &[u8]) -> Vec<u8> {
        let mut out = data.to_vec();
        out.extend(self.mac(kind, data));
        self.rc4.apply_keystream(&mut out);
        out
    }
    fn open(&mut self, kind: u8, mut data: Vec<u8>) -> io::Result<Vec<u8>> {
        self.rc4.apply_keystream(&mut data);
        let split = data.len().checked_sub(self.hash.size()).ok_or_else(|| bad("record too short"))?;
        let mac = data.split_off(split);
        if !same(&mac, &self.mac(kind, &data)) {
            return Err(bad("a message arrived damaged"));
        }
        Ok(data)
    }
}

pub struct Ssl3Stream<S> {
    io: S,
    reading: Option<Channel>,
    writing: Option<Channel>,
    /// Handshake bytes received but not used yet: messages can be split or packed together in records.
    pending: Vec<u8>,
}

impl<S: AsyncRead + AsyncWrite + Unpin> Ssl3Stream<S> {
    /// `host` is the name the DS looked up: it doesn't say so itself.
    pub async fn accept(io: S, identity: &ServerIdentity, host: &str) -> io::Result<Self> {
        let mut s = Ssl3Stream { io, reading: None, writing: None, pending: Vec::new() };
        let mut log = Vec::new();

        let hello = s.message(1, &mut log).await?;
        if hello.len() < 35 || hello[0] != 3 {
            return Err(bad("the client's greeting makes no sense"));
        }
        let client_random = hello[2..34].to_vec();
        let suites_at = 35 + hello[34] as usize;
        let suites_len = hello.get(suites_at..suites_at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize);
        let suites = suites_len
            .and_then(|n| hello.get(suites_at + 2..suites_at + 2 + n))
            .ok_or_else(|| bad("the client's greeting is cut short"))?;
        let Some((suite, hash)) = suites.chunks_exact(2).find_map(|c| match c {
            [0, 4] => Some((4u8, Hash::Md5)),
            [0, 5] => Some((5u8, Hash::Sha1)),
            _ => None,
        }) else {
            s.alert(40).await;
            return Err(bad("the client doesn't offer the encryption a DS uses (RC4)"));
        };

        let mut server_random = [0u8; 32];
        rand::rng().fill_bytes(&mut server_random);
        let mut reply = vec![3, 0];
        reply.extend(server_random);
        reply.extend([0, 0, suite, 0]); // no session id, the suite, no compression
        let mut chain: Vec<u8> = Vec::new();
        for cert in identity.chain_for(host) {
            chain.extend(&(cert.len() as u32).to_be_bytes()[1..]);
            chain.extend(cert);
        }
        let mut certificate = (chain.len() as u32).to_be_bytes()[1..].to_vec();
        certificate.extend(chain);
        let mut flight = Vec::new();
        for (kind, body) in [(2u8, reply), (11, certificate), (14, vec![])] {
            flight.push(kind);
            flight.extend(&(body.len() as u32).to_be_bytes()[1..]);
            flight.extend(body);
        }
        log.extend(&flight);
        s.write_record(HANDSHAKE, &flight).await?;

        let exchange = s.message(16, &mut log).await?;
        // A bad secret must look exactly like a good one until the Finished check, or the key could be probed.
        let mut secret = vec![0u8; 48];
        rand::rng().fill_bytes(&mut secret);
        if let Ok(plain) = identity.key.decrypt_blinded(&mut rand::rng(), Pkcs1v15Encrypt, &exchange) {
            if plain.len() == 48 && plain[..2] == hello[..2] {
                secret = plain;
            }
        }
        let master = derive(&secret, &[&client_random, &server_random], 48);
        let n = hash.size();
        let keys = derive(&master, &[&server_random, &client_random], 2 * n + 32);
        let channel = |mac: &[u8], key: &[u8]| Channel {
            hash,
            mac_key: mac.to_vec(),
            rc4: Rc4::new_from_slice(key).expect("16-byte key"),
            sequence: 0,
        };

        if !s.pending.is_empty() || s.read_record().await? != Some((CHANGE_CIPHER, vec![1])) {
            return Err(bad("expected the switch to encryption"));
        }
        s.reading = Some(channel(&keys[..n], &keys[2 * n..2 * n + 16]));
        let expected = finished(&log, b"CLNT", &master);
        if !same(&s.message(20, &mut log).await?, &expected) {
            return Err(bad("the handshake didn't add up"));
        }

        s.write_record(CHANGE_CIPHER, &[1]).await?;
        s.writing = Some(channel(&keys[n..2 * n], &keys[2 * n + 16..]));
        let mut done = vec![20, 0, 0, 36];
        done.extend(finished(&log, b"SRVR", &master));
        s.write_record(HANDSHAKE, &done).await?;
        Ok(s)
    }

    /// Decrypted data; `None` once the other side is done (a DS simply hangs up).
    pub async fn read(&mut self) -> io::Result<Option<Vec<u8>>> {
        loop {
            match self.read_record().await? {
                None => return Ok(None),
                Some((DATA, data)) if data.is_empty() => continue,
                Some((DATA, data)) => return Ok(Some(data)),
                Some((ALERT, a)) if a == [1, 0] => return Ok(None),
                Some((ALERT, a)) => return Err(alert_error(&a)),
                Some((kind, _)) => return Err(bad(format!("unexpected message type {kind}"))),
            }
        }
    }

    pub async fn write(&mut self, data: &[u8]) -> io::Result<()> {
        for chunk in data.chunks(MAX_RECORD) {
            self.write_record(DATA, chunk).await?;
        }
        Ok(())
    }

    /// Says goodbye and hangs up without waiting: the DS never says goodbye back.
    pub async fn close(mut self) {
        let _ = self.write_record(ALERT, &[1, 0]).await;
        let _ = self.io.shutdown().await;
    }

    async fn alert(&mut self, code: u8) {
        let _ = self.write_record(ALERT, &[2, code]).await;
    }

    async fn message(&mut self, kind: u8, log: &mut Vec<u8>) -> io::Result<Vec<u8>> {
        loop {
            if let Some(&[k, a, b, c]) = self.pending.first_chunk::<4>() {
                let len = u32::from_be_bytes([0, a, b, c]) as usize;
                if k != kind || len > MAX_RECORD {
                    return Err(bad(format!("expected handshake message {kind}, got {k}")));
                }
                if self.pending.len() >= 4 + len {
                    let rest = self.pending.split_off(4 + len);
                    let message = std::mem::replace(&mut self.pending, rest);
                    log.extend(&message);
                    return Ok(message[4..].to_vec());
                }
            }
            match self.read_record().await? {
                Some((HANDSHAKE, data)) => self.pending.extend(data),
                Some((ALERT, a)) => return Err(alert_error(&a)),
                Some((k, _)) => return Err(bad(format!("unexpected message type {k} during the handshake"))),
                None => return Err(bad("the DS hung up during the handshake")),
            }
        }
    }

    async fn read_record(&mut self) -> io::Result<Option<(u8, Vec<u8>)>> {
        let mut header = [0u8; 5];
        if self.io.read(&mut header[..1]).await? == 0 {
            return Ok(None);
        }
        self.io.read_exact(&mut header[1..]).await?;
        let len = u16::from_be_bytes([header[3], header[4]]) as usize;
        if !(CHANGE_CIPHER..=DATA).contains(&header[0]) || header[1] != 3 || len > MAX_RECORD + 2048 {
            return Err(bad("this isn't an SSL 3.0 connection"));
        }
        let mut data = vec![0; len];
        self.io.read_exact(&mut data).await?;
        if let Some(channel) = &mut self.reading {
            data = channel.open(header[0], data)?;
        }
        Ok(Some((header[0], data)))
    }

    async fn write_record(&mut self, kind: u8, data: &[u8]) -> io::Result<()> {
        let body = match &mut self.writing {
            Some(channel) => channel.seal(kind, data),
            None => data.to_vec(),
        };
        let mut record = vec![kind, 3, 0];
        record.extend((body.len() as u16).to_be_bytes());
        record.extend(body);
        self.io.write_all(&record).await
    }
}

fn alert_error(alert: &[u8]) -> io::Error {
    match alert.get(1) {
        Some(42..=48) => bad("the DS doesn't accept the certificate"),
        Some(code) => bad(format!("the DS gave up (alert {code})")),
        None => bad("the DS gave up"),
    }
}
