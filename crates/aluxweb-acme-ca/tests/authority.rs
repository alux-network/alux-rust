//! Holds the certificate authority to the issue laws and to what its certificates say.

use alux_laws_check::SubjectLawsExt as _;
use aluxweb_acme::AcmeObtainExt as _;
use aluxweb_acme::{AcmeCertificateAlg as _, AcmeChallengeKind, AcmeKeyAlg as _};
use aluxweb_acme::{IssueCase, acme_issue_laws};
use aluxweb_acme_ca::AcmeCa;
use aluxweb_acme_sim::SimNames;
use anyhow::{Result, ensure};
use time::{Duration, OffsetDateTime};
use x509_parser::pem::parse_x509_pem;
use x509_parser::prelude::{FromDer as _, X509Certificate};

#[test]
fn the_authority_obeys_the_issue_laws() {
    (|| {
        let names = SimNames::default();
        let authority = AcmeCa::new("Test authority", &["zone.example"], Duration::days(90), names.clone());
        (authority.expect("the authority starts"), names)
    })
    .check()
    .input(IssueCase {
        names: vec!["zone.example".to_owned(), "a.zone.example".to_owned()],
        refused: "elsewhere.example".to_owned(),
    })
    .obeys(acme_issue_laws());
}

#[test]
fn a_certificate_chains_to_the_authority_and_expires_after_its_validity() -> Result<()> {
    let mut names = SimNames::default();
    let mut authority = AcmeCa::new("Test authority", &["zone.example"], Duration::days(30), names.clone())?;
    let (account, key) = (authority.key_new(), authority.key_new());
    let wanted = ["a.zone.example".to_owned()];
    let certificate = authority
        .acme_obtain(&mut names, &account, &key, &wanted, AcmeChallengeKind::Dns)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let now = u64::try_from(OffsetDateTime::now_utc().unix_timestamp())?;
    let expires = authority.certificate_expires(&certificate);
    ensure!(expires > now + 29 * 86_400 && expires <= now + 30 * 86_400, "expires at {expires}, now {now}");

    let (_, root) = parse_x509_pem(authority.authority_pem().as_bytes())?;
    let root = root.parse_x509()?;
    let (_, leaf) = X509Certificate::from_der(&certificate.0)?;
    ensure!(leaf.issuer() == root.subject(), "the certificate names another issuer");
    leaf.verify_signature(Some(root.public_key()))?;
    ensure!(authority.chain_pem(&certificate).matches("BEGIN CERTIFICATE").count() == 2, "the chain is not two");

    let resumed = AcmeCa::from_pem(
        authority.authority_pem(),
        &authority.key_pem(),
        &["zone.example"],
        Duration::days(30),
        names.clone(),
    )?;
    ensure!(resumed.authority_pem() == authority.authority_pem(), "the resumed authority differs");
    Ok(())
}

#[test]
fn an_authority_without_zones_certifies_any_name_and_names_no_constraints() -> Result<()> {
    let mut names = SimNames::default();
    let mut authority = AcmeCa::new("Test authority", &[], Duration::days(30), names.clone())?;
    let (account, key) = (authority.key_new(), authority.key_new());
    let wanted = ["aurora-catalog.example".to_owned(), "app.localhost".to_owned()];
    let certificate = authority
        .acme_obtain(&mut names, &account, &key, &wanted, AcmeChallengeKind::Dns)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    ensure!(authority.certificate_names(&certificate) == wanted, "the certificate names other names");
    let (_, root) = parse_x509_pem(authority.authority_pem().as_bytes())?;
    ensure!(root.parse_x509()?.name_constraints()?.is_none(), "the authority names constraints");
    Ok(())
}
