use crate::jws::{self, Verified};
use crate::{
    AcmeAccountDocument, AcmeAuthorizationDocument, AcmeChallengeDocument, AcmeDirectory, AcmeDocument,
    AcmeFinalizeRequest, AcmeIdentifier, AcmeOrderDocument, AcmeOrderRequest, AcmeProblem, AcmeResource, AcmeServeAlg,
    AcmeSigned,
};
use aluxweb_acme::{
    AcmeChallenge, AcmeChallengeKind, AcmeEvidenceAlg, AcmeFinalizeAlg as _, AcmeOrderAlg as _, AcmeRefusal,
};
use aluxweb_acme_ca::{
    AcmeCa, AcmeCaError, CaAccount, CaOrder, CaRequest, base64url, base64url_decode, point_thumbprint,
};
use serde::de::DeserializeOwned;
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// Counts the unused nonces a server remembers; older ones are forgotten and then refused.
const NONCES_KEPT: usize = 4096;

#[derive(Debug)]
struct Served {
    order: CaOrder,
    names: Vec<String>,
    authorizations: Vec<usize>,
    challenges: Vec<(usize, AcmeChallenge)>,
    proven: BTreeSet<String>,
    chain: Option<usize>,
}

struct State<Evidence> {
    authority: AcmeCa<Evidence>,
    nonces: BTreeMap<u64, String>,
    issued_nonces: u64,
    keys: BTreeMap<usize, Vec<u8>>,
    orders: Vec<Served>,
    authorizations: Vec<(usize, usize)>,
    challenges: Vec<(usize, usize)>,
    chains: Vec<String>,
}

/// Serves an authority as [`AcmeServeAlg`], at the public URL `base` its
/// [`acme_http_api`](crate::AcmeHttpApiExt::acme_http_api) program is served under.
///
/// Every POST is a JWS signed with ES256 by the account's key (a `kid` naming the account URL),
/// or by the embedded JWK for a new account, carrying an unused nonce and its own URL. A
/// challenge is checked when asked and answered `valid` or `invalid`; an invalid one may be asked
/// again.
pub struct AcmeServer<Evidence> {
    base: String,
    state: Mutex<State<Evidence>>,
}

impl<Evidence> AcmeServer<Evidence>
where
    Evidence: AcmeEvidenceAlg,
{
    /// Serves the authority at `base`, for example `https://ca.example/acme`.
    pub fn new(authority: AcmeCa<Evidence>, base: &str) -> Self {
        let state = State {
            authority,
            nonces: BTreeMap::new(),
            issued_nonces: 0,
            keys: BTreeMap::new(),
            orders: Vec::new(),
            authorizations: Vec::new(),
            challenges: Vec::new(),
            chains: Vec::new(),
        };
        Self { base: base.trim_end_matches('/').to_owned(), state: Mutex::new(state) }
    }

    /// Returns the directory URL clients start from.
    #[must_use]
    pub fn directory_url(&self) -> String {
        self.url("/directory")
    }

    /// Returns the authority's certificate as PEM, for the trust stores that accept what it signs.
    #[must_use]
    pub fn authority_pem(&self) -> String {
        self.state().authority.authority_pem().to_owned()
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State<Evidence>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    fn resource_url(&self, resource: AcmeResource) -> String {
        self.url(&match resource {
            AcmeResource::NewAccount => "/new-account".to_owned(),
            AcmeResource::NewOrder => "/new-order".to_owned(),
            AcmeResource::Order(id) => format!("/order/{id}"),
            AcmeResource::Finalize(id) => format!("/order/{id}/finalize"),
            AcmeResource::Authorization(id) => format!("/authz/{id}"),
            AcmeResource::Challenge(id) => format!("/challenge/{id}"),
            AcmeResource::Certificate(id) => format!("/cert/{id}"),
        })
    }

    /// Checks the JWS: readable, for this URL, with an unused nonce, and signed by the key it
    /// names; returns the account it names, if any.
    fn verify(
        &self,
        state: &mut State<Evidence>,
        url: &str,
        jws: &[u8],
    ) -> Result<(Option<usize>, Verified), AcmeProblem> {
        let verified = jws::read(jws).ok_or_else(|| AcmeProblem::new(400, "malformed", "not an ES256 JWS"))?;
        if verified.protected["url"] != url {
            return Err(AcmeProblem::new(401, "unauthorized", "the JWS is signed for another URL"));
        }
        let nonce = verified.protected["nonce"].as_str().unwrap_or_default();
        let issued = state.nonces.iter().find(|(_, kept)| kept.as_str() == nonce).map(|(issued, _)| *issued);
        let issued = issued.ok_or_else(|| AcmeProblem::new(400, "badNonce", "the nonce is unknown or used"))?;
        state.nonces.remove(&issued);
        let (account, point) = match (&verified.jwk, verified.protected["kid"].as_str()) {
            (Some(point), None) => (None, point.clone()),
            (None, Some(kid)) => {
                let account = kid
                    .strip_prefix(&self.url("/account/"))
                    .and_then(|id| id.parse().ok())
                    .filter(|id| state.keys.contains_key(id))
                    .ok_or_else(|| AcmeProblem::refused(&AcmeRefusal::AccountUnknown))?;
                (Some(account), state.keys[&account].clone())
            }
            _ => {
                return Err(AcmeProblem::new(
                    400,
                    "malformed",
                    "the JWS names its key by both or neither of jwk and kid",
                ));
            }
        };
        if !verified.signed_by(&point) {
            return Err(AcmeProblem::new(401, "unauthorized", "the signature does not hold"));
        }
        Ok((account, verified))
    }

    fn order_document(&self, state: &State<Evidence>, id: usize) -> AcmeOrderDocument {
        let served = &state.orders[id];
        let status = match served.chain {
            Some(_) => "valid",
            None if served.names.iter().all(|name| served.proven.contains(name)) => "ready",
            None => "pending",
        };
        AcmeOrderDocument {
            status: status.to_owned(),
            identifiers: served.names.iter().map(|name| AcmeIdentifier::dns(name)).collect(),
            authorizations: served.authorizations.iter().map(|id| self.url(&format!("/authz/{id}"))).collect(),
            finalize: self.url(&format!("/order/{id}/finalize")),
            certificate: served.chain.map(|chain| self.url(&format!("/cert/{chain}"))),
        }
    }

    fn challenge_document(&self, id: usize, challenge: &AcmeChallenge, status: &str) -> AcmeChallengeDocument {
        let kind = match challenge.kind {
            AcmeChallengeKind::Http => "http-01",
            AcmeChallengeKind::Dns => "dns-01",
        };
        AcmeChallengeDocument {
            kind: kind.to_owned(),
            url: self.url(&format!("/challenge/{id}")),
            token: challenge.token.clone(),
            status: status.to_owned(),
            error: None,
        }
    }

    /// Places an order by `account` and numbers its authorizations and challenges.
    fn place(&self, state: &mut State<Evidence>, account: usize, payload: &[u8]) -> Result<AcmeSigned, AcmeProblem> {
        let request: AcmeOrderRequest = parsed(payload)?;
        let names: Vec<String> = request
            .identifiers
            .into_iter()
            .filter(|identifier| identifier.kind == "dns")
            .map(|identifier| identifier.value)
            .collect();
        let order = state.authority.order_place(&CaAccount(account), &names).map_err(refused)?;
        let listed = state.authority.order_challenges(&order).map_err(refused)?;
        let id = state.orders.len();
        let authorizations = (0..names.len())
            .map(|name| {
                state.authorizations.push((id, name));
                state.authorizations.len() - 1
            })
            .collect();
        let challenges = listed
            .into_iter()
            .enumerate()
            .map(|(index, challenge)| {
                state.challenges.push((id, index));
                (state.challenges.len() - 1, challenge)
            })
            .collect();
        state.orders.push(Served { order, names, authorizations, challenges, proven: BTreeSet::new(), chain: None });
        Ok(AcmeSigned {
            location: Some(self.url(&format!("/order/{id}"))),
            document: AcmeDocument::Order(self.order_document(state, id)),
        })
    }

    /// Answers a verified request for the resource by `account`.
    fn perform(
        &self,
        state: &mut State<Evidence>,
        resource: AcmeResource,
        account: usize,
        payload: &[u8],
    ) -> Result<AcmeSigned, AcmeProblem> {
        let unknown = || AcmeProblem::refused(&AcmeRefusal::OrderUnknown);
        let owned = |state: &State<Evidence>, order: usize| {
            state
                .orders
                .get(order)
                .filter(|served| served.order.account.0 == account)
                .map(|_| order)
                .ok_or_else(unknown)
        };
        let answer = |location, document| Ok(AcmeSigned { location, document });
        match resource {
            AcmeResource::NewAccount => Err(AcmeProblem::new(400, "malformed", "a new account embeds its JWK")),
            AcmeResource::NewOrder => self.place(state, account, payload),
            AcmeResource::Order(id) => {
                let id = owned(state, id)?;
                answer(None, AcmeDocument::Order(self.order_document(state, id)))
            }
            AcmeResource::Finalize(id) => {
                let id = owned(state, id)?;
                let request: AcmeFinalizeRequest = parsed(payload)?;
                let csr = base64url_decode(&request.csr).unwrap_or_default();
                let certificate =
                    state.authority.order_finalize(&state.orders[id].order, &CaRequest(csr)).map_err(refused)?;
                let chain = state.authority.chain_pem(&certificate);
                state.chains.push(chain);
                state.orders[id].chain = Some(state.chains.len() - 1);
                answer(Some(self.url(&format!("/order/{id}"))), AcmeDocument::Order(self.order_document(state, id)))
            }
            AcmeResource::Authorization(id) => {
                let (order, name) = *state.authorizations.get(id).ok_or_else(unknown)?;
                let served = &state.orders[owned(state, order)?];
                let name = served.names[name].clone();
                let status = if served.proven.contains(&name) { "valid" } else { "pending" };
                let challenges = served
                    .challenges
                    .iter()
                    .filter(|(_, challenge)| challenge.name == name)
                    .map(|(id, challenge)| self.challenge_document(*id, challenge, status))
                    .collect();
                let identifier = AcmeIdentifier::dns(&name);
                answer(
                    None,
                    AcmeDocument::Authorization(AcmeAuthorizationDocument {
                        status: status.to_owned(),
                        identifier,
                        challenges,
                    }),
                )
            }
            AcmeResource::Challenge(id) => {
                let (order, index) = *state.challenges.get(id).ok_or_else(unknown)?;
                let order = owned(state, order)?;
                let challenge = state.orders[order].challenges[index].1.clone();
                let met = state.authority.challenge_check(&state.orders[order].order, &challenge).map_err(refused)?;
                if met {
                    state.orders[order].proven.insert(challenge.name.clone());
                }
                let document = self.challenge_document(id, &challenge, if met { "valid" } else { "invalid" });
                answer(None, AcmeDocument::Challenge(document))
            }
            AcmeResource::Certificate(id) => {
                let ours =
                    state.orders.iter().any(|served| served.chain == Some(id) && served.order.account.0 == account);
                let chain = state.chains.get(id).filter(|_| ours).ok_or_else(unknown)?;
                answer(None, AcmeDocument::Chain(chain.clone()))
            }
        }
    }
}

impl<Evidence> AcmeServeAlg for AcmeServer<Evidence>
where
    Evidence: AcmeEvidenceAlg,
{
    fn acme_nonce(&self) -> String {
        let mut state = self.state();
        state.issued_nonces += 1;
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_nanos());
        let seed = format!("{}/{}/{nanos}", state.issued_nonces, self.base);
        let nonce = base64url(&Sha256::digest(seed.as_bytes())[..16]);
        let issued = state.issued_nonces;
        state.nonces.insert(issued, nonce.clone());
        while state.nonces.len() > NONCES_KEPT {
            state.nonces.pop_first();
        }
        nonce
    }

    fn acme_directory(&self) -> AcmeDirectory {
        AcmeDirectory {
            new_nonce: self.url("/nonce"),
            new_account: self.url("/new-account"),
            new_order: self.url("/new-order"),
        }
    }

    fn acme_signed(&self, resource: AcmeResource, jws: &[u8]) -> Result<AcmeSigned, AcmeProblem> {
        let mut state = self.state();
        let (account, verified) = self.verify(&mut state, &self.resource_url(resource), jws)?;
        match (resource, account) {
            (AcmeResource::NewAccount, None) => {
                let point = verified.jwk.unwrap_or_default();
                let CaAccount(id) = state.authority.account_of(point_thumbprint(&point));
                state.keys.insert(id, point);
                Ok(AcmeSigned {
                    location: Some(self.url(&format!("/account/{id}"))),
                    document: AcmeDocument::Account(AcmeAccountDocument { status: "valid".to_owned() }),
                })
            }
            (_, Some(account)) => self.perform(&mut state, resource, account, &verified.payload),
            (_, None) => Err(AcmeProblem::new(400, "malformed", "only a new account embeds its JWK")),
        }
    }
}

/// Reads a JSON payload.
fn parsed<Payload>(payload: &[u8]) -> Result<Payload, AcmeProblem>
where
    Payload: DeserializeOwned,
{
    serde_json::from_slice(payload).map_err(|error| AcmeProblem::new(400, "malformed", format!("the payload: {error}")))
}

/// Spells the authority's failure as a problem.
fn refused(error: AcmeCaError) -> AcmeProblem {
    match error {
        AcmeCaError::Refused(refusal) => AcmeProblem::refused(&refusal),
        AcmeCaError::Certificate(error) => AcmeProblem::new(500, "serverInternal", error.to_string()),
    }
}
