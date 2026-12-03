# aluxweb-webpush

`aluxweb-webpush` states what the Web Push protocol does to a notification before it is sent, with no I/O: it encrypts the payload to the browser's subscription keys as one `aes128gcm` record ([RFC 8291](https://www.rfc-editor.org/rfc/rfc8291), [RFC 8188](https://www.rfc-editor.org/rfc/rfc8188)), and identifies the application server to the push service with a signed VAPID token ([RFC 8292](https://www.rfc-editor.org/rfc/rfc8292)). Posting the result to the subscription's endpoint, and choosing fresh keys and salts, is the interpreter's.

| Algebra | Meaning |
| --- | --- |
| [`P256Alg`] | Keys on the P-256 curve: reading one, its public point, agreeing on a secret with a peer (ECDH), signing and verifying (ES256) |
| [`HmacSha256Alg`] | HMAC with SHA-256 |
| [`Aes128GcmAlg`] | Sealing and opening with AES-128-GCM, and the size of the record a notification is sent as |
| [`JwtAlg`] | The JSON Web Token header and VAPID claims a token signs, written as bytes |
| [`WebPushPolicyAlg`] | How long a VAPID claim lasts, which the interpreter chooses |

| Extension | Meaning |
| --- | --- |
| [`HkdfExt`] | HKDF (RFC 5869) with SHA-256, from HMAC |
| [`WebPushExt`] | Encrypting a payload to a browser, decrypting it as the browser does, and the VAPID `Authorization` header |
| [`WebPushLaws`] | The laws, whose program is [`web_push_laws()`]: messages that open only for their browser, and VAPID tokens that verify, for whichever [`Sealing`] and [`Vouching`] a run gives |

The laws compile under the `laws` feature, which an interpreter enables in its `[dev-dependencies]`.

Keys and tokens are written in unpadded base64url through `aluxweb_encoding::Base64Alg`. The VAPID audience is the push resource's origin as `aluxweb-origin` writes it; the interpreter reads it from the endpoint.

Everything is derived from the primitives and the claim's lifetime, so an interpreter supplies only the cryptography, the encodings, and that policy, from whichever library it trusts, and is held to the same laws. A term over them: what is posted to a push service, its body and its `Authorization` header.

```rust
use aluxweb_encoding::Base64Alg;
use alux_ext::ext;
use aluxweb_webpush::{Aes128GcmAlg, HmacSha256Alg, JwtAlg, KeyError, P256Alg, WebPushExt as _, WebPushPolicyAlg};

/// Prepares one notification for a push service.
#[ext(name = PostingExt)]
pub impl<This, Secret> This
where
    This: P256Alg<Secret = Secret> + HmacSha256Alg + Aes128GcmAlg + JwtAlg + Base64Alg + WebPushPolicyAlg,
{
    /// Returns the body encrypted to the browser and the header identifying the server, to the push
    /// service at `audience`, from `now` (seconds since the Unix epoch).
    fn posting(
        &self,
        browser: &[u8],
        auth: &[u8],
        payload: &[u8],
        (one_time, salt): (&Secret, [u8; 16]),
        (server, subject, audience, now): (&Secret, &str, &str, u64),
    ) -> Result<(Vec<u8>, String), KeyError> {
        let body = self.webpush_encrypt(browser, auth, payload, one_time, salt)?;
        Ok((body, self.vapid_authorization(server, subject, audience, now)))
    }
}
```
