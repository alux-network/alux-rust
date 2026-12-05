use aluxweb_acme_ca::{base64url, base64url_decode};
use rcgen::{KeyPair, SigningKey as _};
use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
use serde_json::{Value, json};

/// Holds a JWS whose signature holds for `point`, with what it signs.
pub(crate) struct Verified {
    /// Holds the protected header.
    pub protected: Value,
    /// Holds the uncompressed P-256 point of an embedded JWK, when the header carries one.
    pub jwk: Option<Vec<u8>>,
    /// Holds the decoded payload; empty for POST-as-GET.
    pub payload: Vec<u8>,
    signing_input: Vec<u8>,
    signature: Vec<u8>,
}

impl Verified {
    /// Tells whether the signature holds for the P-256 public key at `point`.
    pub fn signed_by(&self, point: &[u8]) -> bool {
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point).verify(&self.signing_input, &self.signature).is_ok()
    }
}

/// Returns the public JWK of a P-256 key.
pub(crate) fn jwk(key: &KeyPair) -> Value {
    let point = key.public_key_raw();
    let (x, y) = point[1..].split_at(32);
    json!({ "crv": "P-256", "kty": "EC", "x": base64url(x), "y": base64url(y) })
}

/// Returns the uncompressed point a P-256 JWK names.
fn jwk_point(jwk: &Value) -> Option<Vec<u8>> {
    if jwk["kty"] != "EC" || jwk["crv"] != "P-256" {
        return None;
    }
    let x = base64url_decode(jwk["x"].as_str()?)?;
    let y = base64url_decode(jwk["y"].as_str()?)?;
    (x.len() == 32 && y.len() == 32).then(|| [&[4][..], &x, &y].concat())
}

/// Signs the payload (none for POST-as-GET) under the protected header as a flattened JWS.
pub(crate) fn sign(key: &KeyPair, protected: &Value, payload: Option<&Value>) -> Result<Vec<u8>, String> {
    let protected = base64url(protected.to_string().as_bytes());
    let payload = payload.map(|payload| base64url(payload.to_string().as_bytes())).unwrap_or_default();
    let der = key.sign(format!("{protected}.{payload}").as_bytes()).map_err(|error| error.to_string())?;
    let signature = fixed_signature(&der).ok_or("the key signed in an unexpected form")?;
    Ok(json!({ "protected": protected, "payload": payload, "signature": base64url(&signature) })
        .to_string()
        .into_bytes())
}

/// Reads a flattened JWS signed with ES256, without checking whose signature it is.
pub(crate) fn read(body: &[u8]) -> Option<Verified> {
    let jws: Value = serde_json::from_slice(body).ok()?;
    let (protected_text, payload_text) = (jws["protected"].as_str()?, jws["payload"].as_str()?);
    let protected: Value = serde_json::from_slice(&base64url_decode(protected_text)?).ok()?;
    if protected["alg"] != "ES256" {
        return None;
    }
    let jwk = match protected.get("jwk") {
        Some(jwk) => Some(jwk_point(jwk)?),
        None => None,
    };
    Some(Verified {
        jwk,
        payload: base64url_decode(payload_text)?,
        signing_input: format!("{protected_text}.{payload_text}").into_bytes(),
        signature: base64url_decode(jws["signature"].as_str()?)?,
        protected,
    })
}

/// Converts an ASN.1 DER ECDSA signature into the fixed `r || s` form JWS uses.
fn fixed_signature(der: &[u8]) -> Option<Vec<u8>> {
    let integer = |bytes: &[u8]| -> Option<(Vec<u8>, usize)> {
        let (&tag, rest) = bytes.split_first()?;
        let (&length, rest) = rest.split_first()?;
        let value = rest.get(..usize::from(length)).filter(|_| tag == 2)?;
        let value: Vec<u8> = value.iter().copied().skip_while(|byte| *byte == 0).collect();
        let padded = [vec![0; 32usize.checked_sub(value.len())?], value].concat();
        Some((padded, 2 + usize::from(length)))
    };
    let body = der.get(2..).filter(|_| der.first() == Some(&0x30))?;
    let (r, used) = integer(body)?;
    let (s, _) = integer(body.get(used..)?)?;
    Some([r, s].concat())
}
