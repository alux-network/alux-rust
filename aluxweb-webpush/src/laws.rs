use crate::{Aes128GcmAlg, HmacSha256Alg, JwtAlg, KeyError, P256Alg, WebPushExt as _, WebPushPolicyAlg};
use alux_ext::ext;
use alux_laws::laws;
use aluxweb_encoding::Base64Alg;
use anyhow::{Context, Result, anyhow, ensure};

/// A message a law encrypts: the server's and the browser's private key scalars, distinct, the
/// browser's authentication secret, and the payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sealing {
    /// The server's private key scalar.
    pub server: [u8; 32],
    /// The browser's private key scalar.
    pub browser: [u8; 32],
    /// The browser's authentication secret.
    pub auth: [u8; 16],
    /// What is encrypted.
    pub payload: Vec<u8>,
}

/// A VAPID header a law signs: the server's key scalar, its contact, the push service's origin,
/// and the time it is made, in seconds since the Unix epoch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vouching {
    /// The server's private key scalar.
    pub key: [u8; 32],
    /// The server's contact, such as a `mailto:` URL.
    pub subject: String,
    /// The push service's origin, as written.
    pub audience: String,
    /// When the header is made.
    pub now: u64,
}

/// States the laws of the Web Push protocol as checks any interpretation of its primitives must
/// pass, for whichever keys and payloads a harness gives.
#[ext(name = WebPushLaws, defunc(via = laws))]
pub impl<This, Secret> This
where
    This: P256Alg<Secret = Secret> + HmacSha256Alg + Aes128GcmAlg + JwtAlg + Base64Alg + WebPushPolicyAlg,
{
    /// A message reads back only with the browser's key and authentication secret it was
    /// encrypted to, a changed message reads back for nobody, and keys that are not ones are
    /// refused. The server and browser scalars are distinct private keys.
    fn messages_open_only_for_their_browser(&self, sealing: &Sealing) -> Result<()> {
        let Sealing { server, browser, auth, payload } = sealing;
        let payload = payload.as_slice();
        let server = self.p256_secret(server).context("the server's key was refused")?;
        let browser = self.p256_secret(browser).context("the browser's key was refused")?;
        let browser_public = self.p256_public(&browser);
        let message = self.webpush_encrypt(&browser_public, auth, payload, &server, [7; 16]);
        let message = message.map_err(|e| anyhow!("the keys were refused: {e:?}"))?;
        ensure!(self.webpush_decrypt(&browser, auth, &message).as_deref() == Some(payload), "the payload changed");
        let other: Vec<u8> = auth.iter().map(|byte| byte ^ 1).collect();
        ensure!(self.webpush_decrypt(&browser, &other, &message).is_none(), "another secret read the message");
        ensure!(self.webpush_decrypt(&server, auth, &message).is_none(), "another key read the message");
        let mut tampered = message.clone();
        if let Some(last) = tampered.last_mut() {
            *last ^= 1;
        }
        ensure!(self.webpush_decrypt(&browser, auth, &tampered).is_none(), "a changed message was read");
        let refused = self.webpush_encrypt(&browser_public, &auth[..15], payload, &server, [7; 16]);
        ensure!(refused == Err(KeyError::AuthSecret), "a short secret was taken");
        let refused = self.webpush_encrypt(&[4; 65], auth, payload, &server, [7; 16]);
        ensure!(refused == Err(KeyError::PublicKey), "a point off the curve was taken");
        Ok(())
    }

    /// The VAPID header carries the server's public key and a token it signed, whose header
    /// is ES256's and whose claims are the audience, the contact, and an expiry
    /// [`vapid_claim_seconds`](WebPushPolicyAlg::vapid_claim_seconds) after now.
    fn vapid_tokens_verify(&self, vouching: &Vouching) -> Result<()> {
        let Vouching { key, subject, audience, now } = vouching;
        let (subject, audience, now) = (subject.as_str(), audience.as_str(), *now);
        let key = self.p256_secret(key).context("the key was refused")?;
        let header = self.vapid_authorization(&key, subject, audience, now);
        let (token, public) = header
            .strip_prefix("vapid t=")
            .and_then(|rest| rest.split_once(", k="))
            .context("the header is not `vapid t=…, k=…`")?;
        ensure!(public == self.base64url_write(&self.p256_public(&key)), "the header names another key");
        let (signed, signature) = token.rsplit_once('.').context("the token has no signature")?;
        let (head, claims) = signed.split_once('.').context("the token has no claims")?;
        ensure!(
            self.base64url_read(head).context("a token's base64url does not read")? == self.jwt_es256_header(),
            "the token's header is another"
        );
        let expected = self.jwt_vapid_claims(audience, now + self.vapid_claim_seconds(), subject);
        ensure!(
            self.base64url_read(claims).context("a token's base64url does not read")? == expected,
            "the token claims something else"
        );
        let public = self.base64url_read(public).context("a token's base64url does not read")?;
        let signature = self.base64url_read(signature).context("a token's base64url does not read")?;
        ensure!(self.p256_verify(&public, signed.as_bytes(), &signature), "the signature does not verify");
        ensure!(!self.p256_verify(&public, b"something else", &signature), "the signature verifies anything");
        Ok(())
    }
}
