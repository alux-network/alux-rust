use aluxweb_encoding::{Base64Alg, PercentAlg};

/// Interprets base64 and percent-encoding with their alphabets alone.
#[derive(Clone, Copy, Debug, Default)]
pub struct Encoding;

impl Base64Alg for Encoding {
    fn base64_write(&self, bytes: &[u8]) -> String {
        let mut text = written(STANDARD, bytes);
        while !text.len().is_multiple_of(4) {
            text.push('=');
        }
        text
    }

    fn base64_read(&self, text: &str) -> Option<Vec<u8>> {
        if !text.len().is_multiple_of(4) {
            return None;
        }
        let body = text.strip_suffix("==").or_else(|| text.strip_suffix('=')).unwrap_or(text);
        read(STANDARD, body)
    }

    fn base64url_write(&self, bytes: &[u8]) -> String {
        written(URL, bytes)
    }

    fn base64url_read(&self, text: &str) -> Option<Vec<u8>> {
        read(URL, text)
    }
}

impl PercentAlg for Encoding {
    fn percent_encode(&self, bytes: &[u8]) -> String {
        let mut text = String::with_capacity(bytes.len());
        for byte in bytes {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(byte) {
                text.push(char::from(*byte));
            } else {
                text.extend(['%', char::from(HEX[usize::from(byte >> 4)]), char::from(HEX[usize::from(byte & 15)])]);
            }
        }
        text
    }

    fn percent_decode(&self, text: &str) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(text.len());
        let mut rest = text.as_bytes();
        while let [first, tail @ ..] = rest {
            match (first, tail) {
                (b'%', [high, low, after @ ..]) if high.is_ascii_hexdigit() && low.is_ascii_hexdigit() => {
                    bytes.push(digit(*high) << 4 | digit(*low));
                    rest = after;
                }
                (byte, _) => {
                    bytes.push(*byte);
                    rest = tail;
                }
            }
        }
        bytes
    }
}

/// Names the hex digits an escape is written with.
const HEX: &[u8; 16] = b"0123456789ABCDEF";

/// Reads one hex digit.
fn digit(letter: u8) -> u8 {
    char::from(letter).to_digit(16).and_then(|digit| u8::try_from(digit).ok()).unwrap_or_default()
}

/// Names the alphabet of standard base64 (RFC 4648, section 4).
const STANDARD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// Names the alphabet of base64url (RFC 4648, section 5).
const URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Writes the bytes in the alphabet, unpadded.
fn written(alphabet: &[u8; 64], bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = chunk.iter().enumerate().fold(0u32, |group, (i, byte)| group | u32::from(*byte) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            text.push(char::from(alphabet[(group >> (18 - 6 * i) & 63) as usize]));
        }
    }
    text
}

/// Reads unpadded text in the alphabet, or `None` when it is not written in it.
fn read(alphabet: &[u8; 64], text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() * 3 / 4);
    for chunk in text.as_bytes().chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut group = 0u32;
        for (i, letter) in chunk.iter().enumerate() {
            let value = alphabet.iter().position(|known| known == letter)?;
            group |= u32::try_from(value).ok()? << (18 - 6 * i);
        }
        for i in 0..chunk.len() - 1 {
            bytes.push((group >> (16 - 8 * i)).to_be_bytes()[3]);
        }
    }
    Some(bytes)
}
