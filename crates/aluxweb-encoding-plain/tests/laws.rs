//! Holds both interpretations of the encodings to their laws.

use alux_ext::ext;
use alux_laws::LawsCompositionExt as _;
use alux_laws_check::{Fresh, Run, SubjectLawsExt as _};
use aluxweb_encoding::{Base64Alg, Bytes, PercentAlg, Text, base64_laws, percent_laws};
use aluxweb_encoding_plain::Encoding;
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};

/// Interprets base64 with the `base64` crate.
struct Engine;

impl Base64Alg for Engine {
    fn base64_write(&self, bytes: &[u8]) -> String {
        STANDARD.encode(bytes)
    }

    fn base64_read(&self, text: &str) -> Option<Vec<u8>> {
        STANDARD.decode(text).ok()
    }

    fn base64url_write(&self, bytes: &[u8]) -> String {
        URL_SAFE_NO_PAD.encode(bytes)
    }

    fn base64url_read(&self, text: &str) -> Option<Vec<u8>> {
        URL_SAFE_NO_PAD.decode(text).ok()
    }
}

impl PercentAlg for Engine {
    fn percent_encode(&self, bytes: &[u8]) -> String {
        bytes
            .iter()
            .map(|byte| match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(*byte).to_string(),
                _ => format!("%{byte:02X}"),
            })
            .collect()
    }

    fn percent_decode(&self, text: &str) -> Vec<u8> {
        let bytes = text.as_bytes();
        let mut read = Vec::with_capacity(bytes.len());
        let mut at = 0;
        while at < bytes.len() {
            let hex = bytes
                .get(at + 1..at + 3)
                .filter(|hex| hex.iter().all(u8::is_ascii_hexdigit))
                .and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
            match (bytes[at], hex) {
                (b'%', Some(byte)) => {
                    read.push(byte);
                    at += 3;
                }
                (byte, _) => {
                    read.push(byte);
                    at += 1;
                }
            }
        }
        read
    }
}

/// The bytes and text every interpretation is checked on.
#[ext(name = EncodingTestData)]
impl<This, S> This
where
    This: Fn() -> S,
{
    fn with_encoding_data(self) -> Run<(), Fresh<This>> {
        let bytes = |length| Bytes((0..length).map(|n: u8| n.wrapping_mul(37).wrapping_add(250)).collect());
        let texts = ["", "Ada Lovelace", "100% sure", "a/b?c"];
        self.check().inputs(|| (0..12).map(bytes).collect()).inputs(|| texts.map(|text| Text(text.to_owned())).to_vec())
    }
}

#[test]
fn the_plain_encoding_obeys_the_laws() {
    (|| Encoding).with_encoding_data().obeys(base64_laws().join(percent_laws()));
}

#[test]
fn the_base64_crate_obeys_the_laws() {
    (|| Engine).with_encoding_data().obeys(base64_laws().join(percent_laws()));
}

#[test]
fn both_interpretations_write_alike() {
    for length in 0..12 {
        let bytes: Vec<u8> = (0..length).map(|n: u8| n.wrapping_mul(91).wrapping_add(3)).collect();
        assert_eq!(Encoding.base64_write(&bytes), Engine.base64_write(&bytes));
        assert_eq!(Encoding.base64url_write(&bytes), Engine.base64url_write(&bytes));
    }
    assert_eq!(Encoding.base64url_read("A"), None);
    assert_eq!(Encoding.base64url_read("A+=="), None);
    assert_eq!(Encoding.base64_read("AAA"), None);
    assert_eq!(Encoding.percent_encode("a b/é".as_bytes()), "a%20b%2F%C3%A9");
    assert_eq!(Encoding.percent_decode("Ren%c3%A9e 100%"), "Renée 100%".as_bytes());
    assert_eq!(Encoding.percent_decode("Ren%C3%A9e Bront%C3%AB"), "Renée Brontë".as_bytes());
    assert_eq!(Encoding.percent_decode("100% sure"), b"100% sure", "a stray percent is itself");
    assert_eq!(Encoding.percent_decode("50%25"), b"50%");
}
