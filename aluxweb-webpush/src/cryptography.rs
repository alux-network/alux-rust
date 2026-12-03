/// Computes with keys on the P-256 curve, the one Web Push encrypts to and VAPID signs with.
pub trait P256Alg {
    /// Holds a private key.
    type Secret;

    /// Reads a private key from its 32-byte scalar, or `None` when the bytes are not one.
    fn p256_secret(&self, scalar: &[u8; 32]) -> Option<Self::Secret>;

    /// Returns the private key's public point, uncompressed (`0x04`, then x and y).
    fn p256_public(&self, secret: &Self::Secret) -> [u8; 65];

    /// Returns the x coordinate of the point the private key and the peer's public point agree on
    /// (ECDH), or `None` when the peer's bytes are not a point on the curve.
    fn p256_agree(&self, secret: &Self::Secret, peer: &[u8]) -> Option<[u8; 32]>;

    /// Signs the message with ECDSA over SHA-256 (ES256), as `r` then `s`.
    fn p256_sign(&self, secret: &Self::Secret, message: &[u8]) -> [u8; 64];

    /// Tells whether the signature, `r` then `s`, is the public point's ES256 signature of the
    /// message.
    fn p256_verify(&self, public: &[u8], message: &[u8], signature: &[u8]) -> bool;
}

/// Authenticates bytes with HMAC over SHA-256, the function HKDF is built from.
pub trait HmacSha256Alg {
    /// Returns the HMAC-SHA-256 of the parts, taken as one message, under the key.
    fn hmac_sha256(&self, key: &[u8], parts: &[&[u8]]) -> [u8; 32];
}

/// Seals and opens bytes with AES-128 in Galois/Counter Mode.
pub trait Aes128GcmAlg {
    /// Returns the bytes encrypted under the key and nonce, followed by their 16-byte tag.
    fn aes128gcm_seal(&self, key: &[u8; 16], nonce: &[u8; 12], plain: &[u8]) -> Vec<u8>;

    /// Returns what was sealed under the key and nonce, or `None` when the tag does not match.
    fn aes128gcm_open(&self, key: &[u8; 16], nonce: &[u8; 12], sealed: &[u8]) -> Option<Vec<u8>>;

    /// Returns the size of the one record a notification is sent as in the `aes128gcm` content
    /// coding, RFC 8291's `rs` header field.
    fn aes128gcm_record_size(&self) -> u32;
}

/// Writes the JSON Web Tokens (RFC 7519) VAPID signs, as the bytes their parts are encoded from.
pub trait JwtAlg {
    /// Returns the header of a token signed with ES256.
    fn jwt_es256_header(&self) -> Vec<u8>;

    /// Returns the claims of a VAPID token (RFC 8292, section 2): the audience, the push
    /// resource's origin as written; when it expires, in seconds since the Unix epoch; and the
    /// subject, a contact for the server's operator.
    fn jwt_vapid_claims(&self, audience: &str, expires: u64, subject: &str) -> Vec<u8>;
}
