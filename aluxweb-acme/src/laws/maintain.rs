use crate::{
    AcmeAccountAlg, AcmeCertificateAlg, AcmeChallengeKind, AcmeFinalizeAlg, AcmeHeldAlg, AcmeKeyAlg,
    AcmeMaintainExt as _, AcmeOrderAlg, AcmePresentAlg, AcmeRequestAlg,
};
use alux_ext::ext;
use alux_laws::laws;
use anyhow::{Result, ensure};
use std::fmt::Debug;

/// States what keeping certificates for defined names means.
/// What every issuer must do when keeping certificates, with a holder and a store.
#[ext(name = AcmeMaintainLaws, defunc(via = laws))]
pub impl<Issuer, Holder, Store, Key, Account, Order, Request, Certificate, Error> (Issuer, Holder, Store)
where
    Holder: AcmePresentAlg,
    Store: AcmeHeldAlg<Certificate = Certificate, Key = Key>,
    Issuer: AcmeKeyAlg<Key = Key>
        + AcmeAccountAlg<Key = Key, Account = Account, Error = Error>
        + AcmeOrderAlg<Account = Account, Order = Order, Error = Error>
        + AcmeFinalizeAlg<Order = Order, Request = Request, Certificate = Certificate, Error = Error>
        + AcmeRequestAlg<Key = Key, Request = Request>
        + AcmeCertificateAlg<Certificate = Certificate>,
    Error: Debug,
{
    /// Checks, for names the issuer certifies, one it refuses, and an undefined name the store
    /// already holds, that:
    /// - a first pass certifies every certifiable name beyond the renewal window and reports the
    ///   refused one without stopping the others;
    /// - a second pass at the same moment obtains nothing for the certified names;
    /// - once the window reaches their expiry, each is renewed;
    /// - a name that is not defined is never touched.
    fn acme_maintain_laws(&mut self, case: &MaintainCase) -> Result<()> {
        let (issuer, holder, store) = (&mut self.0, &mut self.1, &mut self.2);
        let (names, refused, undefined) = (case.names.as_slice(), case.refused.as_str(), case.undefined.as_str());
        let account = issuer.key_new();
        let (now, window) = (1_000, 3_600);
        let defined: Vec<String> = names.iter().cloned().chain([refused.to_owned()]).collect();
        let kind = AcmeChallengeKind::Http;
        let first = issuer.acme_maintain(holder, store, &account, &defined, kind, now, window);
        ensure!(first.len() == defined.len(), "a first pass tried {} of {} names", first.len(), defined.len());
        for renewal in &first {
            ensure!(renewal.outcome.is_ok() == (renewal.name != refused), "a first pass ended {renewal:?}");
        }
        let mut expiry = u64::MAX;
        for name in names {
            let Some(certificate) = store.held(name) else { anyhow::bail!("{name} holds no certificate") };
            let expires = issuer.certificate_expires(&certificate);
            ensure!(expires > now + window, "{name} expires inside the renewal window");
            ensure!(
                issuer.certificate_names(&certificate) == [name.clone()],
                "{name} holds another name's certificate"
            );
            expiry = expiry.min(expires);
        }

        let again = issuer.acme_maintain(holder, store, &account, names, kind, now, window);
        ensure!(again.is_empty(), "a second pass renewed fresh names: {again:?}");

        let undefined_before = store.held(undefined).map(|certificate| issuer.certificate_expires(&certificate));
        let late = expiry - window;
        let renewed = issuer.acme_maintain(holder, store, &account, names, kind, late, window);
        let tried: Vec<&str> = renewed.iter().map(|renewal| renewal.name.as_str()).collect();
        ensure!(tried.iter().all(|name| names.iter().any(|defined| defined == name)), "it tried {tried:?}");
        ensure!(renewed.iter().all(|renewal| renewal.outcome.is_ok()), "a renewal failed: {renewed:?}");
        ensure!(!renewed.is_empty(), "no certificate was renewed at its window");
        let undefined_after = store.held(undefined).map(|certificate| issuer.certificate_expires(&certificate));
        ensure!(undefined_before == undefined_after, "the undefined name {undefined} was touched");
        Ok(())
    }
}

/// What a maintenance law is asked about: names the issuer certifies, one it refuses, and an
/// undefined name the store already holds.
#[derive(Clone, Debug)]
pub struct MaintainCase {
    /// Names the issuer certifies, held by the holder.
    pub names: Vec<String>,
    /// A name the issuer refuses.
    pub refused: String,
    /// A name the store holds that is not defined.
    pub undefined: String,
}
