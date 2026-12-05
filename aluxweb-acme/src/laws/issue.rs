use crate::{
    AcmeAccountAlg, AcmeAnswerExt as _, AcmeCertificateAlg, AcmeChallengeKind, AcmeEvidenceAlg, AcmeFinalizeAlg,
    AcmeKeyAlg, AcmeObtainExt as _, AcmeOrderAlg, AcmePresentAlg, AcmeRefusal, AcmeRefusalAlg, AcmeRequestAlg,
};
use alux_ext::ext;
use alux_laws::laws;
use anyhow::{Result, bail, ensure};
use std::collections::BTreeSet;
use std::fmt::Debug;

/// States what issuing means, over an issuer and the holder of the names it is asked about.
/// What every issuer must do for the holder of the names it is asked about.
#[ext(name = AcmeIssueLaws, defunc(via = laws))]
pub impl<Issuer, Holder, Key, Account, Order, Request, Certificate, Error> (Issuer, Holder)
where
    Holder: AcmePresentAlg + AcmeEvidenceAlg,
    Issuer: AcmeKeyAlg<Key = Key>
        + AcmeAccountAlg<Key = Key, Account = Account, Error = Error>
        + AcmeOrderAlg<Account = Account, Order = Order, Error = Error>
        + AcmeFinalizeAlg<Order = Order, Request = Request, Certificate = Certificate, Error = Error>
        + AcmeRequestAlg<Key = Key, Request = Request>
        + AcmeCertificateAlg<Certificate = Certificate>
        + AcmeRefusalAlg<Error = Error>,
    Error: Debug,
{
    /// Checks, for names the issuer certifies and one it does not, that:
    /// - presenting the answer for one challenge of either kind per name certifies the request's
    ///   key for exactly those names, and the holder presents nothing afterwards;
    /// - an order is not finalized before its names are proven, nor for a request naming other
    ///   names, nor by an answer bound to another key;
    /// - a name the issuer does not certify is refused when ordered.
    fn acme_issue_laws(&mut self, case: &IssueCase) -> Result<()> {
        let (issuer, holder) = (&mut self.0, &mut self.1);
        let (names, refused) = (case.names.as_slice(), case.refused.as_str());
        let wanted: BTreeSet<String> = names.iter().cloned().collect();
        let account_key = issuer.key_new();
        for kind in [AcmeChallengeKind::Http, AcmeChallengeKind::Dns] {
            let certificate_key = issuer.key_new();
            let certificate = match issuer.acme_obtain(holder, &account_key, &certificate_key, names, kind) {
                Ok(certificate) => certificate,
                Err(error) => bail!("proving every name over {kind:?} did not certify them: {error:?}"),
            };
            let certified: BTreeSet<String> = issuer.certificate_names(&certificate).into_iter().collect();
            ensure!(certified == wanted, "a certificate over {kind:?} names {certified:?}, not {wanted:?}");
            ensure!(issuer.certificate_expires(&certificate) > 0, "a certificate over {kind:?} never was valid");
        }

        let account = issuer.account_open(&account_key).map_err(|error| anyhow::anyhow!("{error:?}"))?;
        let order = issuer.order_place(&account, names).map_err(|error| anyhow::anyhow!("{error:?}"))?;
        let challenges = issuer.order_challenges(&order).map_err(|error| anyhow::anyhow!("{error:?}"))?;
        for challenge in &challenges {
            ensure!(holder.presented(challenge).is_empty(), "the holder still presents {challenge:?}");
        }
        let request = issuer.request(&issuer.key_new(), names);
        let finalized = issuer.order_finalize(&order, &request);
        let refusal = issuer.refused(finalized)?;
        ensure!(matches!(refusal, AcmeRefusal::Unproven(_)), "an unproven order was finalized as {refusal:?}");

        let stranger = issuer.key_new();
        let Some(first) = challenges.first() else { bail!("an order for {names:?} holds no challenge") };
        holder.present(first, issuer.challenge_answer(&stranger, first));
        let checked = issuer.challenge_check(&order, first).map_err(|error| anyhow::anyhow!("{error:?}"))?;
        holder.withdraw(first);
        ensure!(!checked, "an answer bound to another key met {first:?}");

        for challenge in challenges.iter().filter(|challenge| challenge.kind == AcmeChallengeKind::Http) {
            holder.present(challenge, issuer.challenge_answer(&account_key, challenge));
            let checked = issuer.challenge_check(&order, challenge).map_err(|error| anyhow::anyhow!("{error:?}"))?;
            holder.withdraw(challenge);
            ensure!(checked, "a presented answer did not meet {challenge:?}");
        }
        let other = issuer.request(&issuer.key_new(), &[names, &[refused.to_owned()]].concat());
        let finalized = issuer.order_finalize(&order, &other);
        let refusal = issuer.refused(finalized)?;
        ensure!(refusal == AcmeRefusal::RequestMismatch, "a request for other names was finalized as {refusal:?}");
        ensure!(issuer.order_finalize(&order, &request).is_ok(), "a proven order was not finalized");

        let placed = issuer.order_place(&account, &[refused.to_owned()]);
        let refusal = issuer.refused(placed)?;
        ensure!(refusal == AcmeRefusal::NameRejected(refused.to_owned()), "{refused} was ordered as {refusal:?}");
        Ok(())
    }
}

/// Reads the refusal a step ended in.
#[ext(name = AcmeRefusedExt)]
impl<This, Key, Account, Order, Request, Certificate, Error> This
where
    This: AcmeKeyAlg<Key = Key>
        + AcmeAccountAlg<Key = Key, Account = Account, Error = Error>
        + AcmeOrderAlg<Account = Account, Order = Order, Error = Error>
        + AcmeFinalizeAlg<Order = Order, Request = Request, Certificate = Certificate, Error = Error>
        + AcmeRequestAlg<Key = Key, Request = Request>
        + AcmeCertificateAlg<Certificate = Certificate>
        + AcmeRefusalAlg<Error = Error>,
    Error: Debug,
{
    /// Returns the refusal the step ended in.
    fn refused<Value>(&self, step: Result<Value, Error>) -> Result<AcmeRefusal> {
        match step {
            Ok(_) => bail!("a step that must be refused succeeded"),
            Err(error) => match self.acme_refusal(&error) {
                Some(refusal) => Ok(refusal),
                None => bail!("a step failed without a refusal: {error:?}"),
            },
        }
    }
}

/// What an issue law is asked about: names the issuer certifies and one it refuses.
#[derive(Clone, Debug)]
pub struct IssueCase {
    /// Names the issuer certifies, held by the holder.
    pub names: Vec<String>,
    /// A name the issuer refuses.
    pub refused: String,
}
