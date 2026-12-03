use crate::{Base64Alg, PercentAlg};
use alux_ext::ext;
use alux_laws::laws;
use anyhow::{Result, ensure};

/// Bytes a law writes and reads back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bytes(pub Vec<u8>);

/// Text a law decodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text(pub String);

/// States what every interpretation of base64 must do.
#[ext(name = Base64Laws, defunc(via = laws))]
pub impl<This> This
where
    This: Base64Alg,
{
    /// Each encoding reads back exactly the bytes it wrote.
    fn written_bytes_read_back(&self, Bytes(bytes): &Bytes) -> Result<()> {
        let written = self.base64_write(bytes);
        ensure!(self.base64_read(&written).as_deref() == Some(bytes.as_slice()), "base64 {written} does not read back");
        let written = self.base64url_write(bytes);
        ensure!(
            self.base64url_read(&written).as_deref() == Some(bytes.as_slice()),
            "base64url {written} does not read back"
        );
        Ok(())
    }

    /// Standard base64 is padded to whole groups of four letters and base64url is not, and
    /// neither reads what the other writes once a letter only one alphabet has appears.
    fn the_encodings_are_apart(&self, Bytes(bytes): &Bytes) -> Result<()> {
        let padded = self.base64_write(bytes);
        let unpadded = self.base64url_write(bytes);
        ensure!(padded.len().is_multiple_of(4), "base64 {padded} is not padded");
        ensure!(!unpadded.contains('='), "base64url {unpadded} is padded");
        ensure!(padded.trim_end_matches('=').len() == unpadded.len(), "the encodings differ in length");
        if padded.contains(['+', '/']) {
            ensure!(self.base64url_read(&padded).is_none(), "base64url read base64 {padded}");
        }
        if unpadded.contains(['-', '_']) {
            ensure!(self.base64_read(&unpadded).is_none(), "base64 read base64url {unpadded}");
        }
        Ok(())
    }
}

/// States what every interpretation of percent-encoding must do.
#[ext(name = PercentLaws, defunc(via = laws))]
pub impl<This> This
where
    This: PercentAlg,
{
    /// Decoding reads back exactly the bytes encoding wrote, and what it writes holds
    /// nothing but unreserved letters and escapes.
    fn encoded_bytes_decode_back(&self, Bytes(bytes): &Bytes) -> Result<()> {
        let written = self.percent_encode(bytes);
        ensure!(self.percent_decode(&written) == *bytes, "{written} does not decode back");
        ensure!(
            written.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-._~%".contains(&byte)),
            "{written} holds a reserved letter"
        );
        Ok(())
    }

    /// Text with no escape in it decodes as itself, stray `%`s included.
    fn unescaped_text_is_itself(&self, Text(text): &Text) -> Result<()> {
        let stray = [text.replace('%', ""), "%%g%4".to_owned()].concat();
        ensure!(self.percent_decode(&stray) == stray.as_bytes(), "{stray} decoded otherwise");
        Ok(())
    }
}
