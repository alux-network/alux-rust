use crate::Crypto;
use aluxweb_encoding::Base64Alg as _;
use aluxweb_webpush::{KeyError, WebPushExt as _};
use p256::SecretKey;

/// Names where a browser's push subscription receives notifications, and the keys a notification
/// is encrypted to, as `PushSubscription.toJSON()` gives them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Subscription {
    /// The push service's URL for this subscription.
    pub endpoint: String,
    /// The browser's P-256 public key, uncompressed, in unpadded base64url.
    pub p256dh: String,
    /// The browser's 16-byte authentication secret, in unpadded base64url.
    pub auth: String,
}

/// Encrypts the payload to the subscription as RFC 8291 states, with a fresh key pair and salt,
/// in the `aes128gcm` content coding of RFC 8188.
///
/// # Errors
///
/// Returns [`KeyError`] when the subscription's keys cannot be read.
pub fn encrypt(subscription: &Subscription, payload: &[u8]) -> Result<Vec<u8>, KeyError> {
    let browser = Crypto.base64url_read(&subscription.p256dh).ok_or(KeyError::PublicKey)?;
    let auth = Crypto.base64url_read(&subscription.auth).ok_or(KeyError::AuthSecret)?;
    Crypto.webpush_encrypt(&browser, &auth, payload, &fresh_key(), rand::random())
}

/// Makes a new P-256 private key.
pub(crate) fn fresh_key() -> SecretKey {
    loop {
        if let Ok(key) = SecretKey::from_slice(&rand::random::<[u8; 32]>()) {
            return key;
        }
    }
}
