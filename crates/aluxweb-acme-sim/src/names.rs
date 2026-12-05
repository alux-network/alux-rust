use aluxweb_acme::{AcmeChallenge, AcmeEvidenceAlg, AcmePresentAlg};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Holds what every name presents; its clones share it, so an issuer observes what a holder
/// presents.
#[derive(Clone, Debug, Default)]
pub struct SimNames(Arc<Mutex<BTreeMap<AcmeChallenge, Vec<String>>>>);

impl SimNames {
    fn presentations(&self) -> MutexGuard<'_, BTreeMap<AcmeChallenge, Vec<String>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl AcmePresentAlg for SimNames {
    fn present(&mut self, challenge: &AcmeChallenge, answer: String) {
        self.presentations().entry(challenge.clone()).or_default().push(answer);
    }
    fn withdraw(&mut self, challenge: &AcmeChallenge) {
        self.presentations().remove(challenge);
    }
}

impl AcmeEvidenceAlg for SimNames {
    fn presented(&self, challenge: &AcmeChallenge) -> Vec<String> {
        self.presentations().get(challenge).cloned().unwrap_or_default()
    }
}
