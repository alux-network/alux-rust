use crate::{
    AcmeAccountAlg, AcmeCertificateAlg, AcmeChallengeKind, AcmeFinalizeAlg, AcmeKeyAlg, AcmeObtainExt as _,
    AcmeOrderAlg, AcmePresentAlg, AcmeRequestAlg,
};
use alux_ext::ext;

/// Holds the certificate, and the key it certifies, currently served for each name.
pub trait AcmeHeldAlg {
    /// Certifies a key for names until it expires.
    type Certificate;
    /// Is certified.
    type Key;

    /// Returns the certificate held for the name, if any.
    fn held(&self, name: &str) -> Option<Self::Certificate>;
    /// Holds the certificate and its key for the name, in place of any before them.
    fn hold(&mut self, name: &str, certificate: Self::Certificate, key: Self::Key);
}

/// Keeps a certificate for every defined name.
#[ext(name = AcmeMaintainExt)]
pub impl<This, Key, Account, Order, Request, Certificate, Error> This
where
    This: AcmeKeyAlg<Key = Key>
        + AcmeAccountAlg<Key = Key, Account = Account, Error = Error>
        + AcmeOrderAlg<Account = Account, Order = Order, Error = Error>
        + AcmeFinalizeAlg<Order = Order, Request = Request, Certificate = Certificate, Error = Error>
        + AcmeRequestAlg<Key = Key, Request = Request>
        + AcmeCertificateAlg<Certificate = Certificate>,
{
    /// Obtains a certificate, for a new key, for each of `names` that `store` holds none for or
    /// whose certificate expires within `renew_before` seconds of `now`, proving the name with a
    /// challenge of `kind` that `holder` presents, and holds it. Returns the outcome for each name
    /// it tried, in order: a failed name keeps what it held and does not stop the others. Names
    /// outside `names` are left as they are.
    #[allow(clippy::too_many_arguments)]
    fn acme_maintain<Holder, Store>(
        &mut self,
        holder: &mut Holder,
        store: &mut Store,
        account_key: &Key,
        names: &[String],
        kind: AcmeChallengeKind,
        now: u64,
        renew_before: u64,
    ) -> Vec<AcmeRenewal<Error>>
    where
        Holder: AcmePresentAlg,
        Store: AcmeHeldAlg<Certificate = Certificate, Key = Key>,
    {
        let mut renewals = Vec::new();
        for name in names {
            let fresh = store
                .held(name)
                .is_some_and(|certificate| self.certificate_expires(&certificate) > now.saturating_add(renew_before));
            if fresh {
                continue;
            }
            let key = self.key_new();
            let obtained = self.acme_obtain(holder, account_key, &key, std::slice::from_ref(name), kind);
            let outcome = obtained.map(|certificate| {
                let expires = self.certificate_expires(&certificate);
                store.hold(name, certificate, key);
                expires
            });
            renewals.push(AcmeRenewal { name: name.clone(), outcome });
        }
        renewals
    }
}

/// Tells how obtaining a name's certificate ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcmeRenewal<Error> {
    /// Names the DNS name.
    pub name: String,
    /// Holds when the new certificate expires, in seconds since the Unix epoch, or why none was
    /// obtained.
    pub outcome: Result<u64, Error>,
}
