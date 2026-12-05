use aluxweb_acme::{
    AcmeAccountAlg, AcmeAnswerExt as _, AcmeCertificateAlg, AcmeChallenge, AcmeChallengeKind, AcmeEvidenceAlg,
    AcmeFinalizeAlg, AcmeKeyAlg, AcmeOrderAlg, AcmeRefusal, AcmeRefusalAlg, AcmeRequestAlg,
};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

/// Counts the seconds a simulated certificate stays valid, from the epoch.
const SIM_VALID_UNTIL: u64 = 90 * 24 * 60 * 60;

/// Names an open account: its number and the key that signs for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimAccount {
    /// Numbers the account.
    pub id: usize,
    /// Signs for the account.
    pub key: u64,
}

/// Names a placed order by its number and the account that placed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimOrder {
    /// Numbers the order.
    pub id: usize,
    /// Placed it.
    pub account: SimAccount,
}

/// Asks for a key to be certified for names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimRequest {
    /// Is certified.
    pub key: u64,
    /// Names the certificate is asked for.
    pub names: BTreeSet<String>,
}

/// Certifies a key for names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimCertificate {
    /// Is certified.
    pub key: u64,
    /// Names the certificate is valid for.
    pub names: BTreeSet<String>,
    /// Ends its validity, in seconds since the epoch.
    pub expires: u64,
}

#[derive(Debug)]
struct Placed {
    names: BTreeSet<String>,
    challenges: Vec<AcmeChallenge>,
    proven: BTreeSet<String>,
}

/// Issues certificates in memory for names within its zones, checking challenges against what
/// `evidence` observes. Keys are numbers, a thumbprint spells the number, and a digest reverses
/// its text: a vocabulary unlike the real one, so laws do not depend on it.
pub struct SimAcme<Evidence> {
    zones: Vec<String>,
    evidence: Evidence,
    keys: Cell<u64>,
    accounts: BTreeMap<u64, usize>,
    orders: Vec<(usize, Placed)>,
}

impl<Evidence> SimAcme<Evidence> {
    /// Starts with no accounts, certifying the zones' names and their subdomains.
    pub fn new(zones: &[&str], evidence: Evidence) -> Self {
        Self {
            zones: zones.iter().map(|zone| (*zone).to_owned()).collect(),
            evidence,
            keys: Cell::new(0),
            accounts: BTreeMap::new(),
            orders: Vec::new(),
        }
    }

    fn certifies(&self, name: &str) -> bool {
        self.zones
            .iter()
            .any(|zone| name == zone || name.strip_suffix(zone.as_str()).is_some_and(|sub| sub.ends_with('.')))
    }

    fn placed(&self, order: &SimOrder) -> Result<&Placed, AcmeRefusal> {
        match self.orders.get(order.id) {
            Some((account, placed)) if *account == order.account.id => Ok(placed),
            _ => Err(AcmeRefusal::OrderUnknown),
        }
    }
}

impl<Evidence> AcmeKeyAlg for SimAcme<Evidence> {
    type Key = u64;

    fn key_new(&self) -> u64 {
        self.keys.set(self.keys.get() + 1);
        self.keys.get()
    }
    fn key_thumbprint(&self, key: &u64) -> String {
        format!("key{key}")
    }
    fn key_digest(&self, text: &str) -> String {
        text.chars().rev().collect()
    }
}

impl<Evidence> AcmeAccountAlg for SimAcme<Evidence> {
    type Key = u64;
    type Account = SimAccount;
    type Error = AcmeRefusal;

    fn account_open(&mut self, key: &u64) -> Result<SimAccount, AcmeRefusal> {
        let next = self.accounts.len();
        Ok(SimAccount { id: *self.accounts.entry(*key).or_insert(next), key: *key })
    }
}

impl<Evidence> AcmeOrderAlg for SimAcme<Evidence>
where
    Evidence: AcmeEvidenceAlg,
{
    type Account = SimAccount;
    type Order = SimOrder;
    type Error = AcmeRefusal;

    fn order_place(&mut self, account: &SimAccount, names: &[String]) -> Result<SimOrder, AcmeRefusal> {
        if self.accounts.get(&account.key) != Some(&account.id) {
            return Err(AcmeRefusal::AccountUnknown);
        }
        if let Some(name) = names.iter().find(|name| !self.certifies(name)) {
            return Err(AcmeRefusal::NameRejected(name.clone()));
        }
        let id = self.orders.len();
        let challenges = names
            .iter()
            .flat_map(|name| [AcmeChallengeKind::Http, AcmeChallengeKind::Dns].map(|kind| (name, kind)))
            .enumerate()
            .map(|(index, (name, kind))| AcmeChallenge { name: name.clone(), kind, token: format!("t{id}-{index}") })
            .collect();
        let placed = Placed { names: names.iter().cloned().collect(), challenges, proven: BTreeSet::new() };
        self.orders.push((account.id, placed));
        Ok(SimOrder { id, account: *account })
    }
    fn order_challenges(&self, order: &SimOrder) -> Result<Vec<AcmeChallenge>, AcmeRefusal> {
        Ok(self.placed(order)?.challenges.clone())
    }
    fn challenge_check(&mut self, order: &SimOrder, challenge: &AcmeChallenge) -> Result<bool, AcmeRefusal> {
        if !self.placed(order)?.challenges.contains(challenge) {
            return Err(AcmeRefusal::OrderUnknown);
        }
        let answer = self.challenge_answer(&order.account.key, challenge);
        let met = self.evidence.presented(challenge).contains(&answer);
        if met {
            self.orders[order.id].1.proven.insert(challenge.name.clone());
        }
        Ok(met)
    }
}

impl<Evidence> AcmeFinalizeAlg for SimAcme<Evidence> {
    type Order = SimOrder;
    type Request = SimRequest;
    type Certificate = SimCertificate;
    type Error = AcmeRefusal;

    fn order_finalize(&mut self, order: &SimOrder, request: &SimRequest) -> Result<SimCertificate, AcmeRefusal> {
        let placed = self.placed(order)?;
        if let Some(name) = placed.names.difference(&placed.proven).next() {
            return Err(AcmeRefusal::Unproven(name.clone()));
        }
        if request.names != placed.names {
            return Err(AcmeRefusal::RequestMismatch);
        }
        Ok(SimCertificate { key: request.key, names: request.names.clone(), expires: SIM_VALID_UNTIL })
    }
}

impl<Evidence> AcmeRefusalAlg for SimAcme<Evidence> {
    type Error = AcmeRefusal;

    fn acme_refusal(&self, error: &AcmeRefusal) -> Option<AcmeRefusal> {
        Some(error.clone())
    }
}

impl<Evidence> AcmeRequestAlg for SimAcme<Evidence> {
    type Key = u64;
    type Request = SimRequest;

    fn request(&self, key: &u64, names: &[String]) -> SimRequest {
        SimRequest { key: *key, names: names.iter().cloned().collect() }
    }
}

impl<Evidence> AcmeCertificateAlg for SimAcme<Evidence> {
    type Certificate = SimCertificate;

    fn certificate_names(&self, certificate: &SimCertificate) -> Vec<String> {
        certificate.names.iter().cloned().collect()
    }
    fn certificate_expires(&self, certificate: &SimCertificate) -> u64 {
        certificate.expires
    }
}
