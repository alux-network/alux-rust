use crate::{Aes128GcmAlg, HkdfExt, HmacSha256Alg, JwtAlg, P256Alg};
use alux_ext::ext;
use aluxweb_encoding::Base64Alg;

/// Chooses how long a push service may hold the server's identification.
///
/// It is policy, not protocol: RFC 8292 allows up to a day, and the interpreter states how long.
pub trait WebPushPolicyAlg {
    /// Counts the seconds after it is made that a VAPID claim expires.
    fn vapid_claim_seconds(&self) -> u64;
}

/// Derives the Web Push protocol's message encryption (RFC 8291) and the server's identification
/// to push services (RFC 8292) from P-256, HMAC, AES-GCM, JSON Web Tokens, and base64url.
#[ext(name = WebPushExt)]
pub impl<This, Secret> This
where
    This: P256Alg<Secret = Secret> + HmacSha256Alg + Aes128GcmAlg + JwtAlg + Base64Alg + WebPushPolicyAlg,
{
    /// Encrypts the payload to a browser's subscription keys, its public point and 16-byte
    /// authentication secret, as one `aes128gcm` record (RFC 8188) from the server's one-time key
    /// pair and the salt, both of which are to be fresh for every message.
    ///
    /// # Errors
    ///
    /// Returns [`KeyError`] when the browser's public point or authentication secret is not one.
    fn webpush_encrypt(
        &self,
        browser: &[u8],
        auth: &[u8],
        payload: &[u8],
        server: &Secret,
        salt: [u8; 16],
    ) -> Result<Vec<u8>, KeyError> {
        if auth.len() != 16 {
            return Err(KeyError::AuthSecret);
        }
        let server_public = self.p256_public(server);
        let shared = self.p256_agree(server, browser).ok_or(KeyError::PublicKey)?;
        let (key, nonce) = self.webpush_content_keys(&shared, auth, browser, &server_public, &salt);
        let sealed = self.aes128gcm_seal(&key, &nonce, &[payload, &[2]].concat());
        Ok([salt.as_slice(), &self.aes128gcm_record_size().to_be_bytes(), &[65], &server_public, &sealed].concat())
    }

    /// Decrypts a message encrypted to the browser's private key and authentication secret, as
    /// the browser does, or returns `None` when it was not encrypted to them.
    fn webpush_decrypt(&self, browser: &Secret, auth: &[u8], message: &[u8]) -> Option<Vec<u8>> {
        let salt: [u8; 16] = message.get(..16)?.try_into().ok()?;
        let id_length = usize::from(*message.get(20)?);
        let server_public = message.get(21..21 + id_length)?;
        let sealed = message.get(21 + id_length..)?;
        let browser_public = self.p256_public(browser);
        let shared = self.p256_agree(browser, server_public)?;
        let (key, nonce) = self.webpush_content_keys(&shared, auth, &browser_public, server_public, &salt);
        let mut record = self.aes128gcm_open(&key, &nonce, sealed)?;
        let delimiter = record.iter().rposition(|byte| *byte != 0)?;
        (record[delimiter] == 2).then(|| {
            record.truncate(delimiter);
            record
        })
    }

    /// Derives the content encryption key and nonce both ends of a message agree on, from the
    /// shared secret, the browser's authentication secret, both public points, and the salt.
    fn webpush_content_keys(
        &self,
        shared: &[u8; 32],
        auth: &[u8],
        browser_public: &[u8],
        server_public: &[u8],
        salt: &[u8; 16],
    ) -> ([u8; 16], [u8; 12]) {
        let key_info = [b"WebPush: info\0".as_slice(), browser_public, server_public].concat();
        let ikm: [u8; 32] = self.hkdf_expand(&self.hkdf_extract(auth, shared), &key_info);
        let prk = self.hkdf_extract(salt, &ikm);
        (self.hkdf_expand(&prk, b"Content-Encoding: aes128gcm\0"), self.hkdf_expand(&prk, b"Content-Encoding: nonce\0"))
    }

    /// Returns the `Authorization` header that identifies the server, by its key and contact
    /// (such as a `mailto:` or `https:` URL), to the push service whose origin, as written, is the
    /// audience, until `now` (seconds since the Unix epoch) and
    /// [`vapid_claim_seconds`](WebPushPolicyAlg::vapid_claim_seconds).
    fn vapid_authorization(&self, key: &Secret, subject: &str, audience: &str, now: u64) -> String {
        let header = self.base64url_write(&self.jwt_es256_header());
        let claims = self.jwt_vapid_claims(audience, now + self.vapid_claim_seconds(), subject);
        let signed = [header, self.base64url_write(&claims)].join(".");
        let signature = self.base64url_write(&self.p256_sign(key, signed.as_bytes()));
        let public = self.base64url_write(&self.p256_public(key));
        ["vapid t=", &signed, ".", &signature, ", k=", &public].concat()
    }
}

/// Says why a notification could not be encrypted to a subscription.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyError {
    /// The subscription's public key is not a P-256 point.
    PublicKey,
    /// The subscription's authentication secret is not 16 bytes.
    AuthSecret,
}
