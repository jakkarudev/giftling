//! Nintendo's form encoding: `key=value&...`, each value base64 with `+ / =` written as `. - *`.
use base64::{engine::general_purpose::STANDARD_NO_PAD, Engine};
use std::collections::HashMap;

pub fn encode_value(value: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD
        .encode(value)
        .replace('+', ".")
        .replace('/', "-")
        .replace('=', "*")
}

pub fn decode_value(text: &str) -> Option<Vec<u8>> {
    let standard: String = text
        .trim_end_matches(['*', '='])
        .chars()
        .map(|c| match c {
            '.' => '+',
            '-' => '/',
            c => c,
        })
        .collect();
    STANDARD_NO_PAD.decode(standard).ok()
}

pub fn encode(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={}", encode_value(v.as_bytes())))
        .collect::<Vec<_>>()
        .join("&")
}

/// Games escape some characters (`*` as `%2A`) in download requests, but not in login requests.
fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let escaped = (bytes[i] == b'%')
            .then(|| bytes.get(i + 1..i + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        out.push(escaped.unwrap_or(bytes[i]));
        i += if escaped.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Text fields only. Some fields (the DS's own name) are UTF-16, so bytes are mapped one to one.
pub fn decode(body: &[u8]) -> HashMap<String, String> {
    String::from_utf8_lossy(body)
        .trim()
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter_map(|(k, v)| Some((k.to_string(), decode_value(&unescape(v))?.iter().map(|&b| b as char).collect())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_every_byte() {
        let all: Vec<u8> = (0..=255).collect();
        let text = encode_value(&all);
        assert!(!text.contains(['+', '/', '=']));
        assert_eq!(decode_value(&text).unwrap(), all);
    }

    #[test]
    fn reads_what_a_ds_sends() {
        let fields = decode(b"gamecd=Q1BVRg**&action=bG9naW4*");
        assert_eq!(fields["gamecd"], "CPUF");
        assert_eq!(fields["action"], "login");
        let fields = decode(b"gamecd=Q1BVRg%2A%2A&action=Y291bnQ%2A&token=&odd=%2");
        assert_eq!((fields["gamecd"].as_str(), fields["action"].as_str()), ("CPUF", "count"));
    }
}
