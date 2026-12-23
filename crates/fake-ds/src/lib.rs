//! A pretend Nintendo DS. It asks for a Mystery Gift and trades the way the Gen 4 and Gen 5 games do.
//!
//! It shares no code with `event-core` on purpose: a mistake there can't be hidden by the same mistake here.
mod online;
pub use online::{Save, Visit};

use md5::{Digest, Md5};
use rand::Rng;
use rc4::{KeyInit, Rc4, StreamCipher};
use rsa::pkcs1::DecodeRsaPublicKey;
use rsa::{Pkcs1v15Encrypt, PublicKey};
use sha1::Sha1;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::time::Duration;

type Result<T> = std::result::Result<T, String>;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub struct FakeDs {
    pub game_code: String,
    pub dns: SocketAddr,
    /// Real consoles always use 80 and 443; tests can't.
    pub http_port: u16,
    pub https_port: u16,
    /// Which RC4 suite to ask for: 4 is MD5, 5 is SHA-1.
    pub suite: u8,
    pub available_port: u16,
    pub presence_port: u16,
    pub search_port: u16,
    /// The part of its online name that a game makes up itself; differs between cartridges.
    pub brand: String,
}

impl FakeDs {
    /// With the ports a real console uses.
    pub fn new(game_code: &str, dns: SocketAddr) -> Self {
        FakeDs {
            game_code: game_code.into(),
            dns,
            http_port: 80,
            https_port: 443,
            suite: 4,
            available_port: 27900,
            presence_port: 29900,
            search_port: 29901,
            brand: "test123".into(),
        }
    }

    /// Goes through the whole Mystery Gift exchange. `Ok(None)` means "no gift available".
    pub fn receive_gift(&self) -> Result<Option<Vec<u8>>> {
        let test = self.lookup("conntest.nintendowifi.net")?;
        let (head, _) = self.http(SocketAddr::new(test, self.http_port), "GET", "conntest.nintendowifi.net", "/", &[])?;
        if !head.starts_with("HTTP/1.0 200") || !head.contains("X-Organization: Nintendo") {
            return Err(format!("connection test failed: {head}"));
        }

        let gen_5 = self.game_code.starts_with("IR");
        if gen_5 {
            self.go_online(&mut Save::default())?;
        } else {
            self.login(&[("action", "acctcreate"), ("userid", online::USER)], "002")?;
            self.login(&[("action", "login"), ("userid", online::USER)], "001")?;
        }
        let found = self.login(&[("action", "SVCLOC"), ("svc", "9000")], "007")?;
        let host = field(&found, "svchost").ok_or("no download server")?;

        let wanted = match &self.game_code[3..] {
            "D" => "MYSTERY_G".to_string(),
            "O" => "MYSTERY_E".to_string(),
            other => format!("MYSTERY_{other}"),
        };
        let query = [("action", "list"), ("attr1", wanted.as_str()), ("offset", "0"), ("num", "10")];
        let list = if gen_5 {
            self.download(&host, &query)?
        } else if self.download(&host, &[("action", "count")])? == b"0" {
            return Ok(None);
        } else {
            self.download(&host, &query[..1])?
        };
        let list = String::from_utf8(list).map_err(text)?;
        if list == "\r\n" {
            return Ok(None);
        }
        let parts: Vec<&str> = list.trim_end_matches("\r\n").split('\t').collect();
        let [name, _, kind, games, _, size] = parts[..] else { return Err(format!("strange gift list {list:?}")) };
        if gen_5 {
            let own = match &self.game_code[..3] {
                "IRA" => 0x10_0000,
                "IRB" => 0x20_0000,
                "IRD" => 0x40_0000,
                _ => 0x80_0000,
            };
            if kind != wanted || u32::from_str_radix(games, 16).map_err(text)? & own == 0 {
                return Err(format!("not for this game: {list:?}"));
            }
        }
        let gift = self.download(&host, &[("action", "contents"), ("contents", name)])?;
        if gift.len().to_string() != size {
            return Err(format!("expected {size} bytes, got {}", gift.len()));
        }
        Ok(Some(gift))
    }

    fn login(&self, fields: &[(&str, &str)], expected: &str) -> Result<String> {
        let (_, body) = self.https("nas.nintendowifi.net", "/ac", fields)?;
        let body = String::from_utf8(body).map_err(text)?;
        match field(&body, "returncd") {
            Some(code) if code == expected => Ok(body),
            other => Err(format!("{:?} answered {other:?}, expected {expected}", fields[0].1)),
        }
    }

    fn download(&self, host: &str, fields: &[(&str, &str)]) -> Result<Vec<u8>> {
        let (head, body) = self.https(host, "/download", fields)?;
        if head.starts_with("HTTP/1.0 200") { Ok(body) } else { Err(head) }
    }

    fn lookup(&self, name: &str) -> Result<std::net::IpAddr> {
        let mut query = vec![0xD5, 0x01, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        for label in name.split('.') {
            query.push(label.len() as u8);
            query.extend(label.bytes());
        }
        query.extend([0, 0, 1, 0, 1]);
        let socket = UdpSocket::bind("0.0.0.0:0").map_err(text)?;
        socket.set_read_timeout(Some(Duration::from_secs(5))).map_err(text)?;
        socket.send_to(&query, self.dns).map_err(text)?;
        let mut reply = [0u8; 512];
        let n = socket.recv(&mut reply).map_err(|e| format!("DNS didn't answer: {e}"))?;
        if reply[..2] != query[..2] || reply[3] & 15 != 0 || reply[7] == 0 {
            return Err(format!("DNS doesn't know {name}"));
        }
        let ip: [u8; 4] = reply[n - 4..n].try_into().unwrap();
        Ok(ip.into())
    }

    fn request(&self, method: &str, host: &str, path: &str, fields: &[(&str, &str)]) -> Vec<u8> {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let mut all = vec![("gamecd", self.game_code.as_str())];
        // Downloads are shared between twin games: the first field names the twin, the second the real cartridge.
        let mut twin = self.game_code.replace("APA", "ADA").replace("IPK", "IPG");
        if twin.starts_with("IR") {
            twin = "IRAO".into();
        }
        if path == "/download" {
            all = vec![("gamecd", twin.as_str()), ("rhgamecd", self.game_code.as_str())];
        }
        all.extend(fields);
        let encode = |v: &str| STANDARD.encode(v).replace('+', ".").replace('/', "-").replace('=', "*");
        // Real games escape the asterisks in download requests, but not in login requests.
        let escape = |v: String| if path == "/download" { v.replace('*', "%2A") } else { v };
        let body = match method {
            "GET" => String::new(),
            _ => all.iter().map(|(k, v)| format!("{k}={}", escape(encode(v)))).collect::<Vec<_>>().join("&"),
        };
        format!(
            "{method} {path} HTTP/1.1\r\nContent-type: application/x-www-form-urlencoded\r\nHost: {host}\r\n\
             User-Agent: Nitro WiFi SDK/2.2\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .into_bytes()
    }

    fn https_raw(&self, host: &str, path: &str, body: &[u8]) -> Result<(String, Vec<u8>)> {
        let head = format!("POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n", body.len());
        self.encrypted(host, &[head.as_bytes(), body].concat())
    }

    fn http(&self, at: SocketAddr, method: &str, host: &str, path: &str, fields: &[(&str, &str)]) -> Result<(String, Vec<u8>)> {
        let mut s = connect(at)?;
        s.write_all(&self.request(method, host, path, fields)).map_err(text)?;
        let mut all = Vec::new();
        s.read_to_end(&mut all).map_err(text)?;
        split(all)
    }

    fn https(&self, host: &str, path: &str, fields: &[(&str, &str)]) -> Result<(String, Vec<u8>)> {
        self.encrypted(host, &self.request("POST", host, path, fields))
    }

    fn encrypted(&self, host: &str, request: &[u8]) -> Result<(String, Vec<u8>)> {
        let at = SocketAddr::new(self.lookup(host)?, self.https_port);
        let mut tls = OldTls::connect(connect(at)?, self.suite, host)?;
        tls.send(23, request)?;
        let mut all = Vec::new();
        while let Some((kind, data)) = tls.receive()? {
            match kind {
                23 => all.extend(data),
                21 if data == [1, 0] => break,
                _ => return Err(format!("unexpected record {kind}")),
            }
        }
        split(all) // like a DS, hangs up without a goodbye
    }
}

fn connect(at: SocketAddr) -> Result<TcpStream> {
    let s = TcpStream::connect_timeout(&at, Duration::from_secs(5)).map_err(text)?;
    s.set_read_timeout(Some(Duration::from_secs(10))).map_err(text)?;
    Ok(s)
}

fn split(all: Vec<u8>) -> Result<(String, Vec<u8>)> {
    let at = all.windows(4).position(|w| w == b"\r\n\r\n").ok_or("no web answer")?;
    Ok((String::from_utf8_lossy(&all[..at]).into_owned(), all[at + 4..].to_vec()))
}

fn field(body: &str, name: &str) -> Option<String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let value = body.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('='))?;
    let bytes = STANDARD.decode(value.replace('.', "+").replace('-', "/").replace('*', "=")).ok()?;
    String::from_utf8(bytes).ok()
}

/// The client half of SSL 3.0, shaped like the DS's own.
struct OldTls {
    socket: TcpStream,
    md5: bool,
    send_state: Option<(Vec<u8>, Rc4, u64)>,
    receive_state: Option<(Vec<u8>, Rc4, u64)>,
}

fn md5(parts: &[&[u8]]) -> Vec<u8> {
    Md5::digest(parts.concat()).to_vec()
}
fn sha(parts: &[&[u8]]) -> Vec<u8> {
    Sha1::digest(parts.concat()).to_vec()
}
fn stretch(secret: &[u8], seed: &[u8]) -> Vec<u8> {
    ["A", "BB", "CCC", "DDDD", "EEEEE"]
        .iter()
        .flat_map(|label| md5(&[secret, &sha(&[label.as_bytes(), secret, seed])]))
        .collect()
}

impl OldTls {
    fn connect(socket: TcpStream, suite: u8, host: &str) -> Result<Self> {
        let mut t = OldTls { socket, md5: suite == 4, send_state: None, receive_state: None };
        let mut rng = rand::rng();
        let mut random = [0u8; 32];
        rng.fill_bytes(&mut random);

        let mut hello = vec![1, 0, 0, 43, 3, 0];
        hello.extend(random);
        hello.extend([0, 0, 4, 0, suite, 0, 9 - suite, 1, 0]);
        let mut log = hello.clone();
        t.send(22, &hello)?;

        let mut flight = Vec::new();
        while !flight.ends_with(&[14, 0, 0, 0]) {
            match t.receive()? {
                Some((22, data)) => flight.extend(data),
                other => return Err(format!("handshake refused: {other:?}")),
            }
        }
        log.extend(&flight);
        if flight[0] != 2 || flight[4..6] != [3, 0] {
            return Err("not an SSL 3.0 server".into());
        }
        let server_random = flight[6..38].to_vec();
        let after = 39 + flight[38] as usize;
        if flight[after..after + 2] != [0, suite] {
            return Err("the server ignored our first choice".into());
        }
        let certificates = &flight[after + 3..];
        let first_len = u32::from_be_bytes([0, certificates[7], certificates[8], certificates[9]]) as usize;
        let certificate = &certificates[10..10 + first_len];
        // The name is the last one before the validity dates and our key; each `*` stands for one part of it.
        let names: Vec<&[u8]> = certificate.windows(3).enumerate().filter(|(_, w)| *w == [0x55, 4, 3]).map(|(i, _)| {
            &certificate[i + 5..i + 5 + certificate[i + 4] as usize]
        }).collect();
        let name = String::from_utf8_lossy(names.last().ok_or("the certificate has no name")?).into_owned();
        let (a, b): (Vec<&str>, Vec<&str>) = (name.split('.').collect(), host.split('.').collect());
        if a.len() != b.len() || !a.iter().zip(&b).all(|(a, b)| *a == "*" || a == b) {
            return Err(format!("the certificate is for {name}, not {host}"));
        }
        // The public key follows the RSA identifier as a bit string holding SEQUENCE { modulus, exponent }.
        let marker = [0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 1, 1, 5, 0, 3];
        let at = certificate.windows(12).position(|w| w == marker).ok_or("no RSA key in the certificate")? + 12;
        let key_at = at + certificate[at..].windows(2).position(|w| w == [0, 0x30]).ok_or("no RSA key")? + 1;
        let key_len = 3 + certificate[key_at + 2] as usize;
        let key = PublicKey::from_pkcs1_der(&certificate[key_at..key_at + key_len]).map_err(text)?;

        let mut secret = [0u8; 48];
        rng.fill_bytes(&mut secret);
        secret[..2].copy_from_slice(&[3, 0]);
        let sealed = key.encrypt(&mut rng, Pkcs1v15Encrypt, &secret).map_err(text)?;
        let mut exchange = vec![16, 0, 0, sealed.len() as u8];
        exchange.extend(sealed);
        log.extend(&exchange);
        t.send(22, &exchange)?;

        let master = stretch(&secret, &[&random[..], &server_random].concat())[..48].to_vec();
        let keys = stretch(&master, &[&server_random[..], &random].concat());
        let m = if t.md5 { 16 } else { 20 };
        let state = |mac: usize, key: usize| (keys[mac..mac + m].to_vec(), Rc4::new_from_slice(&keys[key..key + 16]).unwrap(), 0);
        let proof = |log: &[u8], who: &[u8]| {
            let a = md5(&[&master, &[0x5C; 48], &md5(&[log, who, &master, &[0x36; 48]])]);
            let b = sha(&[&master, &[0x5C; 40], &sha(&[log, who, &master, &[0x36; 40]])]);
            [vec![20, 0, 0, 36], a, b].concat()
        };
        t.send(20, &[1])?;
        t.send_state = Some(state(0, 2 * m));
        let mine = proof(&log, b"CLNT");
        t.send(22, &mine)?;
        log.extend(&mine);
        if t.receive()? != Some((20, vec![1])) {
            return Err("the server didn't switch to encryption".into());
        }
        t.receive_state = Some(state(m, 2 * m + 16));
        if t.receive()? != Some((22, proof(&log, b"SRVR"))) {
            return Err("the server's proof is wrong".into());
        }
        Ok(t)
    }

    fn mac(md5_suite: bool, key: &[u8], number: u64, kind: u8, data: &[u8]) -> Vec<u8> {
        let head = [&number.to_be_bytes()[..], &[kind], &(data.len() as u16).to_be_bytes()].concat();
        if md5_suite {
            md5(&[key, &[0x5C; 48], &md5(&[key, &[0x36; 48], &head, data])])
        } else {
            sha(&[key, &[0x5C; 40], &sha(&[key, &[0x36; 40], &head, data])])
        }
    }

    fn send(&mut self, kind: u8, data: &[u8]) -> Result<()> {
        let mut body = data.to_vec();
        if let Some((key, rc4, number)) = &mut self.send_state {
            body.extend(Self::mac(self.md5, key, *number, kind, data));
            rc4.apply_keystream(&mut body);
            *number += 1;
        }
        let head = [kind, 3, 0, (body.len() >> 8) as u8, body.len() as u8];
        self.socket.write_all(&[&head[..], &body].concat()).map_err(text)
    }

    fn receive(&mut self) -> Result<Option<(u8, Vec<u8>)>> {
        let mut head = [0u8; 5];
        if self.socket.read(&mut head[..1]).map_err(text)? == 0 {
            return Ok(None);
        }
        self.socket.read_exact(&mut head[1..]).map_err(text)?;
        let mut body = vec![0; u16::from_be_bytes([head[3], head[4]]) as usize];
        self.socket.read_exact(&mut body).map_err(text)?;
        if let Some((key, rc4, number)) = &mut self.receive_state {
            rc4.apply_keystream(&mut body);
            let mac = body.split_off(body.len() - key.len());
            if mac != Self::mac(self.md5, key, *number, head[0], &body) {
                return Err("damaged message".into());
            }
            *number += 1;
        }
        Ok(Some((head[0], body)))
    }
}
