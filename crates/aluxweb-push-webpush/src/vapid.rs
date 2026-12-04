use crate::{Crypto, fresh_key};
use aluxweb_encoding::Base64Alg as _;
use aluxweb_origin::OriginExt as _;
use aluxweb_origin_memory::Origins;
use aluxweb_webpush::{P256Alg as _, WebPushExt as _};
use p256::SecretKey;
use std::fs::OpenOptions;
use std::io::{self, Write as _};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

/// Identifies the application server to push services, as RFC 8292 states: a P-256 key pair whose
/// public half a browser subscribes with, and a contact for the push service's operator.
#[derive(Clone, Debug)]
pub struct Vapid {
    key: SecretKey,
    subject: String,
}

impl Vapid {
    /// Identifies the server with a new key pair and the contact, such as a `mailto:` or `https:`
    /// URL.
    pub fn generate(subject: impl Into<String>) -> Self {
        Self { key: fresh_key(), subject: subject.into() }
    }

    /// Identifies the server with the private key, a 32-byte P-256 scalar in unpadded base64url,
    /// and the contact. Returns `None` for a key that is not one.
    pub fn from_secret(secret: &str, subject: impl Into<String>) -> Option<Self> {
        let bytes = Crypto.base64url_read(secret.trim())?;
        Some(Self { key: SecretKey::from_slice(&bytes).ok()?, subject: subject.into() })
    }

    /// Reads the server's private key from the file, or makes one and keeps it there when the
    /// file does not exist, so the browsers that subscribed with its public half go on receiving.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be read or written, or holds no key.
    pub fn open(path: impl AsRef<Path>, subject: impl Into<String>) -> io::Result<Self> {
        let path = path.as_ref();
        match std::fs::read_to_string(path) {
            Ok(secret) => Self::from_secret(&secret, subject)
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "the file holds no VAPID key")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let vapid = Self::generate(subject);
                write_private(path, &vapid.secret())?;
                Ok(vapid)
            }
            Err(error) => Err(error),
        }
    }

    /// Returns the private key in unpadded base64url.
    pub fn secret(&self) -> String {
        Crypto.base64url_write(&self.key.to_bytes())
    }

    /// Returns the public key a browser subscribes with (`applicationServerKey`): the uncompressed
    /// point in unpadded base64url.
    pub fn public_key(&self) -> String {
        Crypto.base64url_write(&Crypto.p256_public(&self.key))
    }

    /// Returns the `Authorization` header that identifies the server to the push service behind
    /// the endpoint until `now` (seconds since the Unix epoch) and twelve hours. Returns `None`
    /// for an endpoint that is not an absolute URL.
    pub fn authorization(&self, endpoint: &str, now: u64) -> Option<String> {
        let audience = Origins.origin_written(&Origins.origin_of_url(endpoint)?);
        Some(Crypto.vapid_authorization(&self.key, &self.subject, &audience, now))
    }
}

/// Writes a new file only the user the process runs as reads (`0600`), refusing one that exists.
fn write_private(path: &Path, contents: &str) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    options.open(path)?.write_all(contents.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_secret_names_the_same_key() {
        let vapid = Vapid::generate("mailto:ops@example.com");
        let again = Vapid::from_secret(&vapid.secret(), "mailto:ops@example.com").unwrap();
        assert_eq!(again.public_key(), vapid.public_key());
        assert_eq!(Crypto.base64url_read(&vapid.public_key()).unwrap().len(), 65);
    }
}
