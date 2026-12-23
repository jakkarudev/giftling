//! The certificate shown to the DS: a fresh one, signed with the user's own Wii certificate.
//!
//! The DS checks that a chain leads to Nintendo but not that the middle certificate may sign others, so a Wii's
//! client certificate works as a signer (the "nds-constrain't" flaw). The user brings that certificate; the app
//! never includes one.
use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::{Duration, Utc};
use rand::Rng;
use rsa::pkcs1::{DecodeRsaPrivateKey, EncodeRsaPublicKey};
use rsa::pkcs8::DecodePrivateKey;
use rsa::traits::PublicKeyParts;
use rsa::{Pkcs1v15Sign, PrivateKey};
use sha1::{Digest, Sha1};

pub struct ServerIdentity {
    /// DER certificates, ours first.
    pub chain: Vec<Vec<u8>>,
    /// The same for names with four parts: to a DS, each `*` stands for exactly one part.
    pub long_chain: Vec<Vec<u8>>,
    pub key: PrivateKey,
}

fn tlv(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let mut out = vec![tag];
    match body.len() {
        n @ 0..=127 => out.push(n as u8),
        n @ 128..=255 => out.extend([0x81, n as u8]),
        n => {
            out.push(0x82);
            out.extend((n as u16).to_be_bytes());
        }
    }
    out.extend(body);
    out
}

/// Splits the first element off some DER: (tag, contents, whole element, what follows).
fn next(der: &[u8]) -> Option<(u8, &[u8], &[u8], &[u8])> {
    let (&tag, &first) = (der.first()?, der.get(1)?);
    let (len, start) = match first {
        0..=0x7F => (first as usize, 2),
        0x81..=0x83 => {
            let n = (first & 0x7F) as usize;
            (der.get(2..2 + n)?.iter().fold(0, |acc, &b| acc << 8 | b as usize), 2 + n)
        }
        _ => return None,
    };
    let whole = der.get(..start + len)?;
    Some((tag, &whole[start..], whole, &der[start + len..]))
}

fn subject(cert: &[u8]) -> Option<&[u8]> {
    let mut rest = next(next(cert)?.1)?.1;
    if *rest.first()? == 0xA0 {
        rest = next(rest)?.3; // version
    }
    for _ in 0..4 {
        rest = next(rest)?.3; // serial, algorithm, issuer, validity
    }
    Some(next(rest)?.2)
}

const SHA1_RSA: &[u8] = &[0x30, 0x0D, 6, 9, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 1, 5, 5, 0];
const RSA: &[u8] = &[0x30, 0x0D, 6, 9, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 1, 1, 5, 0];

fn common_name(name: &str) -> Vec<u8> {
    let attribute = tlv(0x30, &[&[6, 3, 0x55, 4, 3], &tlv(0x0C, &[name.as_bytes()])]);
    tlv(0x30, &[&tlv(0x31, &[&attribute])])
}

fn make(subject: &[u8], key: &PrivateKey, issuer: &[u8], issuer_key: &PrivateKey) -> Result<Vec<u8>, String> {
    let mut serial = [0u8; 16];
    rand::rng().fill_bytes(&mut serial);
    serial[0] = serial[0] & 0x7F | 0x40;
    // Dated from yesterday, so a clock that is a little off doesn't matter.
    let time = |days| tlv(0x17, &[(Utc::now() + Duration::days(days)).format("%y%m%d%H%M%SZ").to_string().as_bytes()]);
    let public = key.to_public_key().to_pkcs1_der().map_err(|e| e.to_string())?;
    let body = tlv(
        0x30,
        &[
            &[0xA0, 3, 2, 1, 2],
            &tlv(2, &[&serial]),
            SHA1_RSA,
            issuer,
            &tlv(0x30, &[&time(-1), &time(3650)]),
            subject,
            &tlv(0x30, &[RSA, &tlv(3, &[&[0], public.as_bytes()])]),
        ],
    );
    let signature = issuer_key.sign(Pkcs1v15Sign::new::<Sha1>(), &Sha1::digest(&body)).map_err(|e| e.to_string())?;
    Ok(tlv(0x30, &[&body, SHA1_RSA, &tlv(3, &[&[0], &signature])]))
}

fn new_key() -> Result<PrivateKey, String> {
    PrivateKey::new(&mut rand::rng(), 1024).map_err(|e| e.to_string())
}

impl ServerIdentity {
    /// From the Wii certificate and its private key, both as PEM text.
    pub fn from_wii(cert_pem: &str, key_pem: &str) -> Result<Self, String> {
        let base64: String = cert_pem
            .split_once("-----BEGIN CERTIFICATE-----")
            .and_then(|(_, rest)| rest.split_once("-----END CERTIFICATE-----"))
            .map(|(body, _)| body.split_whitespace().collect())
            .ok_or("This file has no certificate in it.")?;
        let wii = STANDARD.decode(base64).map_err(|_| "The certificate file is damaged.")?;
        // OpenSSL writes notes above the key: skip to it.
        let key_text = key_pem.find("-----BEGIN").map(|at| key_pem[at..].trim()).unwrap_or_default();
        let wii_key = PrivateKey::from_pkcs8_pem(key_text)
            .or_else(|_| PrivateKey::from_pkcs1_pem(key_text))
            .map_err(|_| "The private key file can't be read.")?;
        Self::signed_by(wii, &wii_key)
    }

    /// From the `WII_NWC_1_CERT.p12` file as it comes off a Wii.
    pub fn from_p12(file: &[u8], password: &str) -> Result<Self, String> {
        let p12 = p12::PFX::parse(file).map_err(|_| "This isn't a certificate file (.p12), or it's damaged.")?;
        if !p12.verify_mac(password) {
            return Err("That password doesn't open this certificate file.".into());
        }
        let unreadable = |_| "This certificate file can't be read.";
        let certs = p12.cert_x509_bags(password).map_err(unreadable)?;
        let keys = p12.key_bags(password).map_err(unreadable)?;
        let key = keys
            .iter()
            .find_map(|k| PrivateKey::from_pkcs8_der(k).or_else(|_| PrivateKey::from_pkcs1_der(k)).ok())
            .ok_or("This certificate file has no private key in it.")?;
        // The file can also hold Nintendo's own certificate: ours is the one that matches the key.
        let modulus = key.n_bytes();
        let wii = certs
            .into_iter()
            .find(|c| c.windows(modulus.len()).any(|w| *w == *modulus))
            .ok_or("The certificate and the private key in this file don't belong together.")?;
        Self::signed_by(wii, &key)
    }

    fn signed_by(wii: Vec<u8>, wii_key: &PrivateKey) -> Result<Self, String> {
        let issuer = subject(&wii).ok_or("The certificate file is damaged.")?;
        let modulus = wii_key.n_bytes();
        if !wii.windows(modulus.len()).any(|w| *w == *modulus) {
            return Err("This private key doesn't belong to this certificate.".into());
        }
        let key = new_key()?;
        let chain = |name| Ok::<_, String>(vec![make(&common_name(name), &key, issuer, wii_key)?, wii.clone()]);
        Ok(ServerIdentity { chain: chain("*.*.*")?, long_chain: chain("*.*.*.*")?, key })
    }

    /// The certificates to show to a DS that is looking for this server.
    pub fn chain_for(&self, host: &str) -> &[Vec<u8>] {
        if host.split('.').count() == 4 { &self.long_chain } else { &self.chain }
    }

    /// A stand-in for tests and the simulated DS. A real DS refuses it.
    pub fn for_testing() -> Result<Self, String> {
        let (root, wii_key) = (new_key()?, new_key()?);
        let wii = make(&common_name("Pretend Wii"), &wii_key, &common_name("Pretend Root"), &root)?;
        Self::signed_by(wii, &wii_key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsa::pkcs8::{EncodePrivateKey, LineEnding};

    fn pem(der: &[u8]) -> String {
        format!("-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n", STANDARD.encode(der))
    }

    #[test]
    fn opens_a_p12_file() {
        let key = new_key().unwrap();
        let wii = make(&common_name("My Wii"), &key, &common_name("Root"), &key).unwrap();
        let other = make(&common_name("Root"), &new_key().unwrap(), &common_name("Root"), &key).unwrap();
        let key_der = key.to_pkcs8_der().unwrap();
        let file = p12::PFX::new(&wii, key_der.as_bytes(), Some(&other), "alpine", "wii").unwrap().to_der();
        assert_eq!(ServerIdentity::from_p12(&file, "alpine").unwrap().chain[1], wii);
        assert!(ServerIdentity::from_p12(&file, "wrong").err().unwrap().contains("password"));
        assert!(ServerIdentity::from_p12(&file[..file.len() / 2], "alpine").is_err());
        assert!(ServerIdentity::from_p12(b"", "alpine").is_err());
    }

    #[test]
    fn signs_with_the_users_certificate() {
        let wii_key = new_key().unwrap();
        let name = common_name("My Wii");
        let wii = make(&name, &wii_key, &common_name("Root"), &wii_key).unwrap();
        let key_pem = wii_key.to_pkcs8_pem(LineEnding::LF).unwrap();
        let id = ServerIdentity::from_wii(&pem(&wii), &key_pem).unwrap();

        assert_eq!(id.chain[1], wii);
        let (_, inside, _, _) = next(&id.chain[0]).unwrap();
        let (_, _, body, rest) = next(inside).unwrap();
        let signature = &next(next(rest).unwrap().3).unwrap().1[1..];
        wii_key.to_public_key().verify(Pkcs1v15Sign::new::<Sha1>(), &Sha1::digest(body), signature).unwrap();
        assert!(body.windows(name.len()).any(|w| w == name), "issued by the Wii certificate");

        let other = new_key().unwrap().to_pkcs8_pem(LineEnding::LF).unwrap();
        assert!(ServerIdentity::from_wii(&pem(&wii), &other).is_err(), "someone else's key");
        assert!(ServerIdentity::from_wii("nonsense", &key_pem).is_err());
    }
}
