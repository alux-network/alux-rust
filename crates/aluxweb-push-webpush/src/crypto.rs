use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce};
use aluxweb_encoding::Base64Alg;
use aluxweb_encoding_plain::Encoding;
use aluxweb_webpush::{Aes128GcmAlg, HmacSha256Alg, JwtAlg, P256Alg, WebPushPolicyAlg};
use hmac::{Hmac, Mac};
use p256::ecdsa::signature::{Signer, Verifier};
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use p256::elliptic_curve::point::AffineCoordinates;
use p256::{PublicKey, SecretKey};
use serde::Serialize;
use sha2::Sha256;

/// Answers the Web Push protocol's primitives with `RustCrypto`'s `p256`, `hmac`, `sha2`, and
/// `aes-gcm` crates, JSON with `serde_json`, and base64url with `aluxweb-encoding-plain`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Crypto;

impl P256Alg for Crypto {
    type Secret = SecretKey;

    fn p256_secret(&self, scalar: &[u8; 32]) -> Option<SecretKey> {
        SecretKey::from_slice(scalar).ok()
    }

    fn p256_public(&self, secret: &SecretKey) -> [u8; 65] {
        let mut public = [0; 65];
        public.copy_from_slice(&secret.public_key().to_sec1_bytes());
        public
    }

    fn p256_agree(&self, secret: &SecretKey, peer: &[u8]) -> Option<[u8; 32]> {
        let peer = PublicKey::from_sec1_bytes(peer).ok()?;
        let shared = (peer.to_projective() * *secret.to_nonzero_scalar()).to_affine().x();
        Some(shared.into())
    }

    fn p256_sign(&self, secret: &SecretKey, message: &[u8]) -> [u8; 64] {
        let signature: Signature = SigningKey::from(secret).sign(message);
        signature.to_bytes().into()
    }

    fn p256_verify(&self, public: &[u8], message: &[u8], signature: &[u8]) -> bool {
        let (Ok(key), Ok(signature)) = (VerifyingKey::from_sec1_bytes(public), Signature::from_slice(signature)) else {
            return false;
        };
        key.verify(message, &signature).is_ok()
    }
}

impl WebPushPolicyAlg for Crypto {
    /// Lets a push service hold a VAPID claim for twelve hours, under the day RFC 8292 allows.
    fn vapid_claim_seconds(&self) -> u64 {
        12 * 60 * 60
    }
}

impl HmacSha256Alg for Crypto {
    fn hmac_sha256(&self, key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
        let mut mac = <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(key).expect("HMAC takes a key of any length");
        for part in parts {
            mac.update(part);
        }
        mac.finalize().into_bytes().into()
    }
}

impl Aes128GcmAlg for Crypto {
    fn aes128gcm_seal(&self, key: &[u8; 16], nonce: &[u8; 12], plain: &[u8]) -> Vec<u8> {
        let cipher = Aes128Gcm::new(key.into());
        cipher.encrypt(&Nonce::from(*nonce), plain).expect("a notification fits one record")
    }

    fn aes128gcm_open(&self, key: &[u8; 16], nonce: &[u8; 12], sealed: &[u8]) -> Option<Vec<u8>> {
        Aes128Gcm::new(key.into()).decrypt(&Nonce::from(*nonce), sealed).ok()
    }

    fn aes128gcm_record_size(&self) -> u32 {
        4096
    }
}

impl JwtAlg for Crypto {
    fn jwt_es256_header(&self) -> Vec<u8> {
        json(&Header { typ: "JWT", alg: "ES256" })
    }

    fn jwt_vapid_claims(&self, audience: &str, expires: u64, subject: &str) -> Vec<u8> {
        json(&Claims { aud: audience, exp: expires, sub: subject })
    }
}

impl Base64Alg for Crypto {
    fn base64_write(&self, bytes: &[u8]) -> String {
        Encoding.base64_write(bytes)
    }

    fn base64_read(&self, text: &str) -> Option<Vec<u8>> {
        Encoding.base64_read(text)
    }

    fn base64url_write(&self, bytes: &[u8]) -> String {
        Encoding.base64url_write(bytes)
    }

    fn base64url_read(&self, text: &str) -> Option<Vec<u8>> {
        Encoding.base64url_read(text)
    }
}

/// Holds a JSON Web Token's header, its fields in the order VAPID tokens write them.
#[derive(Serialize)]
struct Header {
    typ: &'static str,
    alg: &'static str,
}

/// Holds a VAPID token's claims.
#[derive(Serialize)]
struct Claims<'claims> {
    aud: &'claims str,
    exp: u64,
    sub: &'claims str,
}

/// Writes the value as JSON.
fn json(value: &impl Serialize) -> Vec<u8> {
    serde_json::to_vec(value).expect("a token's fields are written as JSON")
}
