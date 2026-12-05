//! Holds a client over the served program to the issue and maintain laws.

use alux_laws_check::SubjectLawsExt as _;
use aluxweb_acme::{IssueCase, MaintainCase, acme_issue_laws, acme_maintain_laws};
use aluxweb_acme_ca::AcmeCa;
use aluxweb_acme_http::{AcmeClient, AcmeDirect, AcmeServer};
use aluxweb_acme_sim::{SimHeld, SimNames};
use anyhow::Result;
use std::sync::Arc;
use time::Duration;

/// Places the served base under the test origin.
const BASE: &str = "https://ca.example/acme";

fn client(names: &SimNames) -> Result<(Arc<AcmeServer<SimNames>>, AcmeClient<AcmeDirect>)> {
    let authority = AcmeCa::new("Test authority", &["zone.example"], Duration::days(90), names.clone())?;
    let server = Arc::new(AcmeServer::new(authority, BASE));
    let directory = server.directory_url();
    Ok((Arc::clone(&server), AcmeClient::new(AcmeDirect::new(server, BASE)?, &directory)))
}

#[test]
fn a_client_over_the_program_obeys_the_issue_laws() {
    (|| {
        let names = SimNames::default();
        (client(&names).expect("the client starts").1, names)
    })
    .check()
    .input(IssueCase {
        names: vec!["zone.example".to_owned(), "a.zone.example".to_owned()],
        refused: "elsewhere.example".to_owned(),
    })
    .obeys(acme_issue_laws());
}

#[test]
fn a_client_over_the_program_obeys_the_maintain_laws() {
    (|| {
        let names = SimNames::default();
        (client(&names).expect("the client starts").1, names, SimHeld::default())
    })
    .check()
    .input(MaintainCase {
        names: vec!["zone.example".to_owned(), "a.zone.example".to_owned()],
        refused: "elsewhere.example".to_owned(),
        undefined: "b.zone.example".to_owned(),
    })
    .obeys(acme_maintain_laws());
}
