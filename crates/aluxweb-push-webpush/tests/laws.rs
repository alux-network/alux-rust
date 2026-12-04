//! Holds the `Crypto` sealing and vouching to every law `aluxweb-webpush` states.

use alux_laws_check::SubjectLawsExt as _;
use aluxweb_encoding::Base64Alg as _;
use aluxweb_push_webpush::Crypto;
use aluxweb_webpush::{JwtAlg as _, P256Alg as _, Sealing, Vouching, WebPushExt as _, web_push_laws};
use anyhow::{Context as _, Result, ensure};

/// Names the plain text of RFC 8291's example message (section 5).
const EXAMPLE_PLAIN: &[u8] = b"When I grow up, I want to be a watermelon";
/// Names the example's application server private key.
const EXAMPLE_SERVER: &str = "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw";
/// Names the example's browser private key.
const EXAMPLE_BROWSER: &str = "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94";
/// Names the example's browser public key, the subscription's `p256dh`.
const EXAMPLE_BROWSER_PUBLIC: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
/// Names the example's authentication secret, the subscription's `auth`.
const EXAMPLE_AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";
/// Names the example's salt.
const EXAMPLE_SALT: &str = "DGv6ra1nlYgDCS1FRnbzlw";
/// Names the example's encrypted message.
const EXAMPLE_MESSAGE: &str = "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN";

/// Reads base64url the example states.
fn decoded(text: &str) -> Result<Vec<u8>> {
    Crypto.base64url_read(text).context("the example's base64url does not read")
}

/// Reads one of the example's private key scalars.
fn scalar(text: &str) -> Result<[u8; 32]> {
    decoded(text)?.try_into().ok().context("a private key is not 32 bytes")
}

#[test]
fn the_rfc_8291_example_is_reproduced() -> Result<()> {
    let server = Crypto.p256_secret(&scalar(EXAMPLE_SERVER)?).context("the server's key was refused")?;
    let browser = Crypto.p256_secret(&scalar(EXAMPLE_BROWSER)?).context("the browser's key was refused")?;
    let browser_public = decoded(EXAMPLE_BROWSER_PUBLIC)?;
    ensure!(Crypto.p256_public(&browser).as_slice() == browser_public, "the browser's key has another public point");
    let auth = decoded(EXAMPLE_AUTH)?;
    let salt = decoded(EXAMPLE_SALT)?.try_into().ok().context("the salt is not 16 bytes")?;
    let message = Crypto.webpush_encrypt(&browser_public, &auth, EXAMPLE_PLAIN, &server, salt);
    let message = message.ok().context("the example's keys were refused")?;
    let written = Crypto.base64url_write(&message);
    ensure!(written == EXAMPLE_MESSAGE, "the example encrypts to {written}");
    let read = Crypto.webpush_decrypt(&browser, &auth, &message);
    ensure!(read.as_deref() == Some(EXAMPLE_PLAIN), "the browser reads {read:?}");
    Ok(())
}

#[test]
fn the_vapid_claims_are_written_as_before() -> Result<()> {
    ensure!(Crypto.jwt_es256_header() == br#"{"typ":"JWT","alg":"ES256"}"#, "the header is written otherwise");
    let claims = Crypto.jwt_vapid_claims("https://push.example.net:8443", 1_000, "mailto:ops@example.com");
    let expected = r#"{"aud":"https://push.example.net:8443","exp":1000,"sub":"mailto:ops@example.com"}"#;
    ensure!(claims == expected.as_bytes(), "the claims are written otherwise");
    Ok(())
}

#[test]
fn the_rustcrypto_primitives_obey_the_web_push_laws() -> Result<()> {
    let sealing = Sealing {
        server: scalar(EXAMPLE_SERVER)?,
        browser: scalar(EXAMPLE_BROWSER)?,
        auth: decoded(EXAMPLE_AUTH)?.try_into().ok().context("the secret is not 16 bytes")?,
        payload: br#"{"title":"Lunch","body":"Soup is served"}"#.to_vec(),
    };
    let vouching = Vouching {
        key: scalar(EXAMPLE_SERVER)?,
        subject: "mailto:ops@example.com".to_owned(),
        audience: "https://push.example.net:8443".to_owned(),
        now: 1_000,
    };
    (|| Crypto).check().input(sealing).input(vouching).obeys(web_push_laws());
    Ok(())
}
