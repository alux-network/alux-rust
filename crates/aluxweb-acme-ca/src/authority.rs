use crate::codec::{CaCertificate, CaRequest, P256Codec};
use crate::encoding::{base64url, sha256};
use aluxweb_acme::{
    AcmeAccountAlg, AcmeAnswerExt as _, AcmeCertificateAlg, AcmeChallenge, AcmeChallengeKind, AcmeEvidenceAlg,
    AcmeFinalizeAlg, AcmeKeyAlg, AcmeOrderAlg, AcmeRefusal, AcmeRefusalAlg, AcmeRequestAlg,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rcgen::{
    BasicConstraints, CertificateParams, CertificateSigningRequestParams, DistinguishedName, DnType, DnValue,
    ExtendedKeyUsagePurpose, GeneralSubtree, IsCa, Issuer, KeyPair, KeyUsagePurpose, NameConstraints,
    PKCS_ECDSA_P256_SHA256, SanType, SerialNumber,
};
use rustls_pki_types::CertificateSigningRequestDer;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;
use time::{Duration, OffsetDateTime};

/// Bounds how long the authority's own certificate is valid.
const AUTHORITY_VALIDITY: Duration = Duration::days(10 * 365);

/// Backdates every certificate so a clock slightly behind still accepts it.
const BACKDATE: Duration = Duration::hours(1);

/// Says why the authority refused a step or could not perform it.
#[derive(Debug, Error)]
pub enum AcmeCaError {
    /// The authority refused the step.
    #[error("refused: {0:?}")]
    Refused(AcmeRefusal),
    /// Building or signing a certificate failed.
    #[error("certificate: {0}")]
    Certificate(#[from] rcgen::Error),
}

/// Names an open account by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaAccount(pub usize);

/// Names a placed order by its number and the account that placed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaOrder {
    /// Numbers the order.
    pub id: usize,
    /// Placed it.
    pub account: CaAccount,
}

#[derive(Debug)]
struct Placed {
    account: usize,
    names: BTreeSet<String>,
    challenges: Vec<AcmeChallenge>,
    proven: BTreeSet<String>,
}

/// Issues certificates for names within its zones, signed by its own CA key, after checking
/// challenges against what `evidence` observes.
pub struct AcmeCa<Evidence> {
    zones: Vec<String>,
    validity: Duration,
    evidence: Evidence,
    issuer: Issuer<'static, KeyPair>,
    authority: String,
    accounts: BTreeMap<String, usize>,
    thumbprints: Vec<String>,
    orders: Vec<Placed>,
}

impl<Evidence> AcmeCa<Evidence> {
    /// Starts an authority with a new key, named `name`, certifying the zones' names and their
    /// subdomains for `validity` each; no zones certifies any name, and its certificate then names
    /// no constraints.
    ///
    /// # Errors
    /// Fails when the key or the authority's certificate cannot be made.
    pub fn new(name: &str, zones: &[&str], validity: Duration, evidence: Evidence) -> Result<Self, rcgen::Error> {
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256)?;
        let mut params = CertificateParams::new(Vec::<String>::new())?;
        params.distinguished_name = DistinguishedName::new();
        params.distinguished_name.push(DnType::CommonName, name);
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        params.name_constraints = (!zones.is_empty()).then(|| NameConstraints {
            permitted_subtrees: zones.iter().map(|zone| GeneralSubtree::DnsName((*zone).to_owned())).collect(),
            excluded_subtrees: Vec::new(),
        });
        let now = OffsetDateTime::now_utc();
        params.not_before = now - BACKDATE;
        params.not_after = now + AUTHORITY_VALIDITY;
        let authority = params.self_signed(&key)?.pem();
        Ok(Self::with_issuer(zones, validity, evidence, Issuer::new(params, key), authority))
    }

    /// Resumes an authority from its certificate and key, both PEM, as
    /// [`authority_pem`](Self::authority_pem) and [`key_pem`](Self::key_pem) returned them.
    ///
    /// # Errors
    /// Fails when either cannot be read.
    pub fn from_pem(
        authority: &str,
        key: &str,
        zones: &[&str],
        validity: Duration,
        evidence: Evidence,
    ) -> Result<Self, rcgen::Error> {
        let issuer = Issuer::from_ca_cert_pem(authority, KeyPair::from_pem(key)?)?;
        Ok(Self::with_issuer(zones, validity, evidence, issuer, authority.to_owned()))
    }

    fn with_issuer(
        zones: &[&str],
        validity: Duration,
        evidence: Evidence,
        issuer: Issuer<'static, KeyPair>,
        authority: String,
    ) -> Self {
        Self {
            zones: zones.iter().map(|zone| (*zone).to_owned()).collect(),
            validity,
            evidence,
            issuer,
            authority,
            accounts: BTreeMap::new(),
            thumbprints: Vec::new(),
            orders: Vec::new(),
        }
    }

    /// Returns the authority's certificate as PEM, for the trust stores that accept what it signs.
    #[must_use]
    pub fn authority_pem(&self) -> &str {
        &self.authority
    }

    /// Returns the authority's private key as PEM, for keeping it across restarts.
    #[must_use]
    pub fn key_pem(&self) -> String {
        self.issuer.key().serialize_pem()
    }

    /// Returns the certificate followed by the authority's, as PEM: the chain a server presents.
    #[must_use]
    pub fn chain_pem(&self, certificate: &CaCertificate) -> String {
        let leaf = pem_block("CERTIFICATE", &certificate.0);
        format!("{leaf}{}", self.authority)
    }

    /// Opens the account of the key with this thumbprint, or returns the one it already opened:
    /// an authority reached over the network sees only the account's public key.
    pub fn account_of(&mut self, thumbprint: String) -> CaAccount {
        if let Some(account) = self.accounts.get(&thumbprint) {
            return CaAccount(*account);
        }
        let account = self.thumbprints.len();
        self.thumbprints.push(thumbprint.clone());
        self.accounts.insert(thumbprint, account);
        CaAccount(account)
    }

    fn certifies(&self, name: &str) -> bool {
        self.zones.is_empty()
            || self
                .zones
                .iter()
                .any(|zone| name == zone || name.strip_suffix(zone.as_str()).is_some_and(|sub| sub.ends_with('.')))
    }

    fn placed(&self, order: &CaOrder) -> Result<&Placed, AcmeCaError> {
        match self.orders.get(order.id) {
            Some(placed) if placed.account == order.account.0 => Ok(placed),
            _ => Err(AcmeCaError::Refused(AcmeRefusal::OrderUnknown)),
        }
    }

    fn sign(&self, request: &CaRequest, names: &BTreeSet<String>) -> Result<CaCertificate, AcmeCaError> {
        let refused = |refusal| AcmeCaError::Refused(refusal);
        let der = CertificateSigningRequestDer::from(request.0.as_slice());
        let mut csr =
            CertificateSigningRequestParams::from_der(&der).map_err(|_| refused(AcmeRefusal::RequestMalformed))?;
        let asked: BTreeSet<String> = csr
            .params
            .subject_alt_names
            .iter()
            .map(|name| match name {
                SanType::DnsName(name) => Some(name.as_str().to_owned()),
                _ => None,
            })
            .collect::<Option<_>>()
            .ok_or(refused(AcmeRefusal::RequestMismatch))?;
        if &asked != names {
            return Err(refused(AcmeRefusal::RequestMismatch));
        }
        // A subject common name, as public authorities check, must be one of the names.
        if let Some(common) = csr.params.distinguished_name.get(&DnType::CommonName) {
            let common = match common {
                DnValue::Utf8String(name) => name.clone(),
                DnValue::PrintableString(name) => name.as_str().to_owned(),
                _ => String::new(),
            };
            if !names.contains(&common) {
                return Err(refused(AcmeRefusal::RequestMismatch));
            }
        }
        let now = OffsetDateTime::now_utc();
        let params = &mut csr.params;
        params.distinguished_name = DistinguishedName::new();
        if let Some(first) = names.first() {
            params.distinguished_name.push(DnType::CommonName, first.as_str());
        }
        params.not_before = now - BACKDATE;
        params.not_after = now + self.validity;
        params.serial_number = Some(serial(&request.0));
        params.is_ca = IsCa::ExplicitNoCa;
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        params.use_authority_key_identifier_extension = true;
        Ok(CaCertificate(csr.signed_by(&self.issuer)?.der().to_vec()))
    }
}

/// Spells DER as one PEM block of this label.
fn pem_block(label: &str, der: &[u8]) -> String {
    let text = STANDARD.encode(der);
    let lines: Vec<&str> =
        text.as_bytes().chunks(64).map(|line| std::str::from_utf8(line).unwrap_or_default()).collect();
    format!("-----BEGIN {label}-----\n{}\n-----END {label}-----\n", lines.join("\n"))
}

/// Returns a positive serial number unique to this request and moment.
fn serial(request: &[u8]) -> SerialNumber {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    let mut bytes = sha256(&[request, &nanos.to_be_bytes()].concat())[..16].to_vec();
    bytes[0] &= 0x7f;
    SerialNumber::from(bytes)
}

/// Returns an unguessable token for a challenge.
fn token(thumbprint: &str, order: usize, index: usize) -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    base64url(&sha256(format!("{thumbprint}/{order}/{index}/{nanos}").as_bytes()))
}

impl<Evidence> AcmeKeyAlg for AcmeCa<Evidence> {
    type Key = KeyPair;

    fn key_new(&self) -> KeyPair {
        P256Codec.key_new()
    }
    fn key_thumbprint(&self, key: &KeyPair) -> String {
        P256Codec.key_thumbprint(key)
    }
    fn key_digest(&self, text: &str) -> String {
        P256Codec.key_digest(text)
    }
}

impl<Evidence> AcmeRequestAlg for AcmeCa<Evidence> {
    type Key = KeyPair;
    type Request = CaRequest;

    fn request(&self, key: &KeyPair, names: &[String]) -> CaRequest {
        P256Codec.request(key, names)
    }
}

impl<Evidence> AcmeCertificateAlg for AcmeCa<Evidence> {
    type Certificate = CaCertificate;

    fn certificate_names(&self, certificate: &CaCertificate) -> Vec<String> {
        P256Codec.certificate_names(certificate)
    }
    fn certificate_expires(&self, certificate: &CaCertificate) -> u64 {
        P256Codec.certificate_expires(certificate)
    }
}

impl<Evidence> AcmeAccountAlg for AcmeCa<Evidence> {
    type Key = KeyPair;
    type Account = CaAccount;
    type Error = AcmeCaError;

    fn account_open(&mut self, key: &KeyPair) -> Result<CaAccount, AcmeCaError> {
        Ok(self.account_of(P256Codec.key_thumbprint(key)))
    }
}

impl<Evidence> AcmeOrderAlg for AcmeCa<Evidence>
where
    Evidence: AcmeEvidenceAlg,
{
    type Account = CaAccount;
    type Order = CaOrder;
    type Error = AcmeCaError;

    fn order_place(&mut self, account: &CaAccount, names: &[String]) -> Result<CaOrder, AcmeCaError> {
        let Some(thumbprint) = self.thumbprints.get(account.0) else {
            return Err(AcmeCaError::Refused(AcmeRefusal::AccountUnknown));
        };
        if let Some(name) = names.iter().find(|name| !self.certifies(name)) {
            return Err(AcmeCaError::Refused(AcmeRefusal::NameRejected(name.clone())));
        }
        let id = self.orders.len();
        let challenges = names
            .iter()
            .flat_map(|name| [AcmeChallengeKind::Http, AcmeChallengeKind::Dns].map(|kind| (name, kind)))
            .enumerate()
            .map(|(index, (name, kind))| AcmeChallenge {
                name: name.clone(),
                kind,
                token: token(thumbprint, id, index),
            })
            .collect();
        let names = names.iter().cloned().collect();
        self.orders.push(Placed { account: account.0, names, challenges, proven: BTreeSet::new() });
        Ok(CaOrder { id, account: *account })
    }
    fn order_challenges(&self, order: &CaOrder) -> Result<Vec<AcmeChallenge>, AcmeCaError> {
        Ok(self.placed(order)?.challenges.clone())
    }
    fn challenge_check(&mut self, order: &CaOrder, challenge: &AcmeChallenge) -> Result<bool, AcmeCaError> {
        if !self.placed(order)?.challenges.contains(challenge) {
            return Err(AcmeCaError::Refused(AcmeRefusal::OrderUnknown));
        }
        let answer = self.thumbprint_answer(&self.thumbprints[order.account.0], challenge);
        let met = self.evidence.presented(challenge).contains(&answer);
        if met {
            self.orders[order.id].proven.insert(challenge.name.clone());
        }
        Ok(met)
    }
}

impl<Evidence> AcmeFinalizeAlg for AcmeCa<Evidence> {
    type Order = CaOrder;
    type Request = CaRequest;
    type Certificate = CaCertificate;
    type Error = AcmeCaError;

    fn order_finalize(&mut self, order: &CaOrder, request: &CaRequest) -> Result<CaCertificate, AcmeCaError> {
        let placed = self.placed(order)?;
        if let Some(name) = placed.names.difference(&placed.proven).next() {
            return Err(AcmeCaError::Refused(AcmeRefusal::Unproven(name.clone())));
        }
        self.sign(request, &placed.names)
    }
}

impl<Evidence> AcmeRefusalAlg for AcmeCa<Evidence> {
    type Error = AcmeCaError;

    fn acme_refusal(&self, error: &AcmeCaError) -> Option<AcmeRefusal> {
        match error {
            AcmeCaError::Refused(refusal) => Some(refusal.clone()),
            AcmeCaError::Certificate(_) => None,
        }
    }
}
