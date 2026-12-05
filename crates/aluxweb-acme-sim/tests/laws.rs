//! Holds the simulated issuer to the issue and maintain laws.

use alux_laws_check::SubjectLawsExt as _;
use aluxweb_acme::{IssueCase, MaintainCase, acme_issue_laws, acme_maintain_laws};
use aluxweb_acme_sim::{SimAcme, SimHeld, SimNames};

#[test]
fn the_model_obeys_the_issue_laws() {
    (|| {
        let names = SimNames::default();
        (SimAcme::new(&["zone.example"], names.clone()), names)
    })
    .check()
    .input(IssueCase {
        names: vec!["zone.example".to_owned(), "a.zone.example".to_owned()],
        refused: "elsewhere.example".to_owned(),
    })
    .obeys(acme_issue_laws());
}

#[test]
fn the_model_obeys_the_maintain_laws() {
    (|| {
        let names = SimNames::default();
        (SimAcme::new(&["zone.example"], names.clone()), names, SimHeld::default())
    })
    .check()
    .input(MaintainCase {
        names: vec!["zone.example".to_owned(), "a.zone.example".to_owned()],
        refused: "elsewhere.example".to_owned(),
        undefined: "b.zone.example".to_owned(),
    })
    .obeys(acme_maintain_laws());
}
