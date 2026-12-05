use alux_ext::ext;

/// Introduces keys and states the encodings that bind a challenge answer to one.
pub trait AcmeKeyAlg {
    /// Signs for an account or is certified by a certificate.
    type Key;

    /// Returns a fresh key.
    fn key_new(&self) -> Self::Key;
    /// Returns the key's thumbprint: the text that names the key inside a challenge answer.
    fn key_thumbprint(&self, key: &Self::Key) -> String;
    /// Returns the digest a DNS record presents in place of a key authorization.
    fn key_digest(&self, text: &str) -> String;
}

/// Opens accounts: an account is the key that signs for it.
pub trait AcmeAccountAlg {
    /// Signs for the account.
    type Key;
    /// Names an open account.
    type Account;
    /// Says why the issuer refused or failed.
    type Error;

    /// Opens the account the key signs for, or returns the one it already opened.
    ///
    /// # Errors
    /// Returns the issuer's refusal, or its failure to decide.
    fn account_open(&mut self, key: &Self::Key) -> Result<Self::Account, Self::Error>;
}

/// Places orders and proves control of their names.
pub trait AcmeOrderAlg {
    /// Names an open account.
    type Account;
    /// Names a placed order.
    type Order;
    /// Says why the issuer refused or failed.
    type Error;

    /// Places an order for one certificate naming exactly `names`; refuses a name the issuer does
    /// not certify.
    ///
    /// # Errors
    /// Returns the issuer's refusal, or its failure to decide.
    fn order_place(&mut self, account: &Self::Account, names: &[String]) -> Result<Self::Order, Self::Error>;
    /// Returns the challenges that prove control of the order's names: each name can be proven by
    /// meeting any one of its challenges.
    ///
    /// # Errors
    /// Returns the issuer's refusal, or its failure to decide.
    fn order_challenges(&self, order: &Self::Order) -> Result<Vec<AcmeChallenge>, Self::Error>;
    /// Asks the issuer to check the challenge now, and returns whether its name presented the
    /// answer bound to the order's account key.
    ///
    /// # Errors
    /// Returns the issuer's refusal, or its failure to decide.
    fn challenge_check(&mut self, order: &Self::Order, challenge: &AcmeChallenge) -> Result<bool, Self::Error>;
}

/// Certifies a request once its order's names are proven.
pub trait AcmeFinalizeAlg {
    /// Names a placed order.
    type Order;
    /// Asks for a key to be certified for some names.
    type Request;
    /// Certifies a key for names until it expires.
    type Certificate;
    /// Says why the issuer refused or failed.
    type Error;

    /// Certifies the request's key for the order's names; refuses while any name is unproven or
    /// when the request names other names.
    ///
    /// # Errors
    /// Returns the issuer's refusal, or its failure to decide.
    fn order_finalize(
        &mut self,
        order: &Self::Order,
        request: &Self::Request,
    ) -> Result<Self::Certificate, Self::Error>;
}

/// Reads an issuer's failure as the refusal it states, when it is one.
pub trait AcmeRefusalAlg {
    /// Says why the issuer refused or failed.
    type Error;

    /// Returns the refusal, or `None` for a failure that is not the issuer's decision.
    fn acme_refusal(&self, error: &Self::Error) -> Option<AcmeRefusal>;
}

/// Builds certificate requests.
pub trait AcmeRequestAlg {
    /// Is certified by a certificate.
    type Key;
    /// Asks for a key to be certified for some names.
    type Request;

    /// Asks for `key` to be certified for exactly `names`, signed by that key.
    fn request(&self, key: &Self::Key, names: &[String]) -> Self::Request;
}

/// Reads certificates.
pub trait AcmeCertificateAlg {
    /// Certifies a key for names until it expires.
    type Certificate;

    /// Returns the names the certificate is valid for, in any order.
    fn certificate_names(&self, certificate: &Self::Certificate) -> Vec<String>;
    /// Returns when the certificate stops being valid, in seconds since the Unix epoch.
    fn certificate_expires(&self, certificate: &Self::Certificate) -> u64;
}

/// Presents challenge answers at names one controls: an HTTP resource or a DNS record.
pub trait AcmePresentAlg {
    /// Starts presenting the answer for the challenge at its name.
    fn present(&mut self, challenge: &AcmeChallenge, answer: String);
    /// Stops presenting any answer for the challenge.
    fn withdraw(&mut self, challenge: &AcmeChallenge);
}

/// Observes what names present, as an issuer checking a challenge does.
pub trait AcmeEvidenceAlg {
    /// Returns every answer the challenge's name presents for it now.
    fn presented(&self, challenge: &AcmeChallenge) -> Vec<String>;
}

/// Derives a challenge's answer from the key that must have made it.
#[ext(name = AcmeAnswerExt)]
pub impl<This, Key> This
where
    This: AcmeKeyAlg<Key = Key>,
{
    /// Returns what a name presents to meet the challenge for the key with this thumbprint: the
    /// key authorization (the token bound to the thumbprint) as an HTTP resource, or its digest
    /// as a DNS record. An issuer holds only the account's thumbprint, so it checks with this.
    fn thumbprint_answer(&self, thumbprint: &str, challenge: &AcmeChallenge) -> String {
        let authorization = format!("{}.{thumbprint}", challenge.token);
        match challenge.kind {
            AcmeChallengeKind::Http => authorization,
            AcmeChallengeKind::Dns => self.key_digest(&authorization),
        }
    }

    /// Returns what a name presents to meet the challenge for the key.
    fn challenge_answer(&self, key: &Key, challenge: &AcmeChallenge) -> String {
        self.thumbprint_answer(&self.key_thumbprint(key), challenge)
    }
}

/// Obtains a certificate the way an ACME client does.
#[ext(name = AcmeObtainExt)]
pub impl<This, Key, Account, Order, Request, Certificate, Error> This
where
    This: AcmeKeyAlg<Key = Key>
        + AcmeAccountAlg<Key = Key, Account = Account, Error = Error>
        + AcmeOrderAlg<Account = Account, Order = Order, Error = Error>
        + AcmeFinalizeAlg<Order = Order, Request = Request, Certificate = Certificate, Error = Error>
        + AcmeRequestAlg<Key = Key, Request = Request>,
{
    /// Opens the account `account_key` signs for, orders a certificate for `names`, meets one
    /// challenge of `kind` per name by having `holder` present its answer for as long as the check
    /// takes, and has `certificate_key` certified for the names. A name the holder could not prove
    /// leaves the order unproven, which the issuer refuses to finalize.
    fn acme_obtain<Holder>(
        &mut self,
        holder: &mut Holder,
        account_key: &Key,
        certificate_key: &Key,
        names: &[String],
        kind: AcmeChallengeKind,
    ) -> Result<Certificate, Error>
    where
        Holder: AcmePresentAlg,
    {
        let account = self.account_open(account_key)?;
        let order = self.order_place(&account, names)?;
        for challenge in self.order_challenges(&order)?.into_iter().filter(|challenge| challenge.kind == kind) {
            holder.present(&challenge, self.challenge_answer(account_key, &challenge));
            let checked = self.challenge_check(&order, &challenge);
            holder.withdraw(&challenge);
            checked?;
        }
        self.order_finalize(&order, &self.request(certificate_key, names))
    }
}

/// Names how a challenge is met.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AcmeChallengeKind {
    /// The name serves the key authorization over plain HTTP at a well-known path (`http-01`).
    Http,
    /// The name's challenge subdomain holds the key authorization's digest as text (`dns-01`).
    Dns,
}

/// Asks a name to present an answer that proves the account's key controls it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AcmeChallenge {
    /// Names the DNS name to prove.
    pub name: String,
    /// Says how the answer is presented.
    pub kind: AcmeChallengeKind,
    /// Distinguishes this challenge; the answer binds it to the account's key.
    pub token: String,
}

/// States why an issuer refused a step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AcmeRefusal {
    /// The account is not open at this issuer.
    AccountUnknown,
    /// The order is not placed at this issuer, or by another account.
    OrderUnknown,
    /// The issuer does not certify this name.
    NameRejected(String),
    /// This name of the order is not proven yet.
    Unproven(String),
    /// The request names other names than the order.
    RequestMismatch,
    /// The request cannot be read or its signature does not hold.
    RequestMalformed,
}
