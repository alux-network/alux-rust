use crate::encoding::{base64url, sha256};
use aluxweb_acme::{AcmeCertificateAlg, AcmeKeyAlg, AcmeRequestAlg};
use rcgen::{CertificateParams, DistinguishedName, KeyPair, PKCS_ECDSA_P256_SHA256};
use x509_parser::extensions::GeneralName;
use x509_parser::prelude::{FromDer as _, X509Certificate};

/// Holds a certificate signing request (PKCS #10) as DER.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaRequest(pub Vec<u8>);

/// Holds an issued certificate as DER.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaCertificate(pub Vec<u8>);

/// Interprets keys, requests and certificates as ACME spells them on the wire: P-256 keys named
/// by RFC 7638 thumbprints, SHA-256 digests, PKCS #10 requests and X.509 certificates. An
/// authority and a client share it.
#[derive(Clone, Copy, Debug, Default)]
pub struct P256Codec;

/// Returns the RFC 7638 thumbprint of a P-256 public key, given as its uncompressed point: the
/// digest of its JWK with the required members in lexical order and no whitespace.
#[must_use]
pub fn point_thumbprint(point: &[u8]) -> String {
    let (x, y) = point.get(1..).unwrap_or_default().split_at(point.len().saturating_sub(1) / 2);
    let jwk = format!(r#"{{"crv":"P-256","kty":"EC","x":"{}","y":"{}"}}"#, base64url(x), base64url(y));
    base64url(&sha256(jwk.as_bytes()))
}

impl AcmeKeyAlg for P256Codec {
    type Key = KeyPair;

    /// Returns a new P-256 key.
    ///
    /// # Panics
    /// Panics when the system cannot provide randomness.
    fn key_new(&self) -> KeyPair {
        KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).expect("the system provides randomness for a P-256 key")
    }
    fn key_thumbprint(&self, key: &KeyPair) -> String {
        point_thumbprint(key.public_key_raw())
    }
    fn key_digest(&self, text: &str) -> String {
        base64url(&sha256(text.as_bytes()))
    }
}

impl AcmeRequestAlg for P256Codec {
    type Key = KeyPair;
    type Request = CaRequest;

    /// Returns the request, or an empty one, which no authority reads, when a name is not a DNS
    /// name.
    fn request(&self, key: &KeyPair, names: &[String]) -> CaRequest {
        // The names travel as subject alternative names; the subject stays empty instead of rcgen's
        // placeholder common name, which public authorities refuse.
        let request = CertificateParams::new(names.to_vec()).and_then(|mut params| {
            params.distinguished_name = DistinguishedName::new();
            params.serialize_request(key)
        });
        CaRequest(request.map(|request| request.der().to_vec()).unwrap_or_default())
    }
}

impl AcmeCertificateAlg for P256Codec {
    type Certificate = CaCertificate;

    /// Returns the certificate's DNS names, or none when it cannot be read.
    fn certificate_names(&self, certificate: &CaCertificate) -> Vec<String> {
        let Ok((_, parsed)) = X509Certificate::from_der(&certificate.0) else { return Vec::new() };
        let Ok(Some(names)) = parsed.subject_alternative_name() else { return Vec::new() };
        names
            .value
            .general_names
            .iter()
            .filter_map(|name| match name {
                GeneralName::DNSName(name) => Some((*name).to_owned()),
                _ => None,
            })
            .collect()
    }
    /// Returns when the certificate expires, or the epoch when it cannot be read.
    fn certificate_expires(&self, certificate: &CaCertificate) -> u64 {
        X509Certificate::from_der(&certificate.0)
            .ok()
            .and_then(|(_, parsed)| u64::try_from(parsed.validity().not_after.timestamp()).ok())
            .unwrap_or(0)
    }
}
