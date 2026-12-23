//! Tells the DS that every Nintendo server lives at our address. Everything else doesn't exist.
use std::net::Ipv4Addr;

const OURS: &[&str] = &["nintendowifi.net", "gamestats.com", "gamestats2.com", "pkvldtprod.nintendo.co.jp"];

fn is_ours(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    OURS.iter().any(|d| name.strip_suffix(d).is_some_and(|rest| rest.is_empty() || rest.ends_with('.')))
}

/// Answers one DNS query. Returns the name asked for, and the reply; `None` when it isn't a DNS query.
pub fn answer(query: &[u8], ip: Ipv4Addr) -> Option<(String, Vec<u8>)> {
    let header = query.get(..12)?;
    if header[2] & 0x80 != 0 || u16::from_be_bytes([header[4], header[5]]) == 0 {
        return None; // a reply, or no question
    }
    let mut labels = Vec::new();
    let mut at = 12;
    loop {
        let len = *query.get(at)? as usize;
        at += 1;
        if len == 0 {
            break;
        }
        if len > 63 {
            return None;
        }
        labels.push(String::from_utf8_lossy(query.get(at..at + len)?).into_owned());
        at += len;
    }
    let question = query.get(12..at + 4)?;
    let kind = u16::from_be_bytes([query[at], query[at + 1]]);
    let name = labels.join(".");

    // The DS checks its DNS server with a question about the root: that must succeed, with a root SOA record.
    let root = name.is_empty();
    let redirect = kind == 1 && is_ours(&name);
    let exists = root || is_ours(&name);

    let mut reply = header[..2].to_vec();
    reply.extend([0x81, if exists { 0x80 } else { 0x83 }]);
    reply.extend([0, 1, 0, redirect as u8, 0, root as u8, 0, 0]);
    reply.extend(question);
    if redirect {
        reply.extend(&query[12..at]); // the name, written out in full
        reply.extend([0, 1, 0, 1, 0, 0, 0, 60, 0, 4]);
        reply.extend(ip.octets());
    }
    if root {
        let mut soa = Vec::new();
        for host in ["a.root-servers.net", "nstld.verisign-grs.com"] {
            for label in host.split('.') {
                soa.push(label.len() as u8);
                soa.extend(label.as_bytes());
            }
            soa.push(0);
        }
        for n in [2026010100u32, 1800, 900, 604800, 86400] {
            soa.extend(n.to_be_bytes());
        }
        reply.extend([0, 0, 6, 0, 1, 0, 1, 0x51, 0x80]);
        reply.extend((soa.len() as u16).to_be_bytes());
        reply.extend(soa);
    }
    Some((if root { ".".into() } else { name }, reply))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(name: &str) -> Vec<u8> {
        let mut q = vec![0x12, 0x34, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        for label in name.split('.').filter(|l| !l.is_empty()) {
            q.push(label.len() as u8);
            q.extend(label.as_bytes());
        }
        q.extend([0, 0, 1, 0, 1]);
        q
    }

    #[test]
    fn only_nintendo_names_point_to_us() {
        let ip = Ipv4Addr::new(192, 168, 1, 20);
        let (name, reply) = answer(&query("nas.nintendowifi.net"), ip).unwrap();
        assert_eq!(name, "nas.nintendowifi.net");
        assert!(reply.starts_with(&[0x12, 0x34, 0x81, 0x80]) && reply.ends_with(&[192, 168, 1, 20]));
        for ours in ["syachi2ds.available.gs.nintendowifi.net", "pkvldtprod.nintendo.co.jp"] {
            assert_eq!(answer(&query(ours), ip).unwrap().1[3], 0x80, "{ours}");
        }
        for other in ["example.com", "evilnintendowifi.net", "www.nintendo.co.jp"] {
            assert_eq!(answer(&query(other), ip).unwrap().1[3], 0x83, "{other}");
        }
        assert_eq!(answer(&query(""), ip).unwrap().1[8..10], [0, 1], "root question gets an SOA");
    }

    #[test]
    fn survives_every_truncation() {
        let q = query("nas.nintendowifi.net");
        for n in 0..q.len() {
            assert!(answer(&q[..n], Ipv4Addr::LOCALHOST).is_none());
        }
    }
}
