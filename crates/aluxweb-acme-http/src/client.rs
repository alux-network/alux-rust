use crate::{
    AcmeAuthorizationDocument, AcmeChallengeDocument, AcmeDirectory, AcmeFinalizeRequest, AcmeIdentifier,
    AcmeOrderDocument, AcmeOrderRequest, AcmeProblem, jws,
};
use alux_http::HttpMethod;
use alux_http_direct::DirectResponse;
use aluxweb_acme::{
    AcmeAccountAlg, AcmeCertificateAlg, AcmeChallenge, AcmeChallengeKind, AcmeFinalizeAlg, AcmeKeyAlg, AcmeOrderAlg,
    AcmeRefusal, AcmeRefusalAlg, AcmeRequestAlg,
};
use aluxweb_acme_ca::{CaCertificate, CaRequest, P256Codec, base64url};
use rcgen::KeyPair;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;
use std::thread;
use std::time::{Duration, Instant};
use x509_parser::pem::parse_x509_pem;

/// Says why a step at a remote authority did not succeed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcmeClientError {
    /// The authority refused the step.
    Refused(AcmeRefusal),
    /// The authority could not be reached.
    Unreachable(String),
    /// The authority answered outside the protocol, or with a problem that is no refusal.
    Protocol(String),
}

impl fmt::Display for AcmeClientError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => write!(formatter, "refused: {refusal:?}"),
            Self::Unreachable(why) => write!(formatter, "unreachable: {why}"),
            Self::Protocol(why) => write!(formatter, "protocol: {why}"),
        }
    }
}

impl std::error::Error for AcmeClientError {}

/// Names an account by its URL at the authority, the `kid` its requests carry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientAccount(pub String);

/// Names an order by its URL and the account that placed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientOrder {
    /// Locates the order.
    pub url: String,
    /// Placed it.
    pub account: ClientAccount,
}

/// Holds an issued certificate chain as PEM, with the leaf certificate it starts with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientChain {
    /// Holds the chain the authority returned, leaf first.
    pub pem: String,
    /// Holds the leaf as DER.
    pub leaf: CaCertificate,
}

/// Carries requests to an ACME server and brings back its answers.
pub trait AcmeTransport {
    /// Sends the body to the full URL with the method, and returns the answer, or why none
    /// arrived.
    ///
    /// # Errors
    /// Returns why the server could not be reached.
    fn exchange(&self, method: HttpMethod, url: &str, body: Vec<u8>) -> Result<DirectResponse, String>;
}

impl ClientChain {
    /// Reads a PEM chain whose first certificate is the leaf.
    #[must_use]
    pub fn from_pem(pem: String) -> Option<Self> {
        let (_, leaf) = parse_x509_pem(pem.as_bytes()).ok()?;
        Some(Self { leaf: CaCertificate(leaf.contents), pem })
    }
}

#[derive(Default)]
struct Session {
    directory: Option<AcmeDirectory>,
    nonce: Option<String>,
    keys: BTreeMap<String, KeyPair>,
    challenges: BTreeMap<AcmeChallenge, String>,
    /// Says why the last failed check failed, as the authority explained it.
    unproven: Option<String>,
}

/// Reaches an ACME authority through `transport`, starting from its directory URL.
pub struct AcmeClient<Transport> {
    transport: Transport,
    directory_url: String,
    session: RefCell<Session>,
    poll: Duration,
}

/// Bounds how long the client waits for an authority to check a challenge or issue a certificate.
const POLL_FOR: Duration = Duration::from_mins(2);

type Answer<Value> = Result<Value, AcmeClientError>;

impl<Transport> AcmeClient<Transport>
where
    Transport: AcmeTransport,
{
    /// Starts a client of the authority whose directory is at `directory_url`.
    pub fn new(transport: Transport, directory_url: &str) -> Self {
        Self {
            transport,
            directory_url: directory_url.to_owned(),
            session: RefCell::new(Session::default()),
            poll: Duration::from_secs(2),
        }
    }

    /// Sets how long the client waits between reads of a resource the authority is still working
    /// on, when the authority names no `Retry-After`.
    #[must_use]
    pub fn with_poll(mut self, poll: Duration) -> Self {
        self.poll = poll;
        self
    }

    /// Reads the resource until `settled` accepts it, waiting as the authority's `Retry-After`
    /// asks (or the client's poll interval) between reads, for at most two minutes.
    fn poll_until<Document>(
        &self,
        url: &str,
        account: &ClientAccount,
        mut current: (Document, Option<Duration>),
        settled: impl Fn(&Document) -> bool,
    ) -> Answer<Document>
    where
        Document: DeserializeOwned,
    {
        let started = Instant::now();
        while !settled(&current.0) {
            if started.elapsed() > POLL_FOR {
                return Err(AcmeClientError::Protocol(format!("the authority did not finish {url} in time")));
            }
            thread::sleep(current.1.unwrap_or(self.poll).min(Duration::from_secs(10)));
            let response = self.post::<()>(url, Signer::Account(&account.0), None)?;
            current = (document(&response)?, retry_after(&response));
        }
        Ok(current.0)
    }

    fn exchange(&self, method: HttpMethod, url: &str, body: Vec<u8>) -> Answer<DirectResponse> {
        let response = self.transport.exchange(method, url, body).map_err(AcmeClientError::Unreachable)?;
        if let Some(nonce) = response.header("replay-nonce") {
            self.session.borrow_mut().nonce = Some(nonce.to_owned());
        }
        Ok(response)
    }

    fn directory(&self) -> Answer<AcmeDirectory> {
        if let Some(directory) = self.session.borrow().directory.clone() {
            return Ok(directory);
        }
        let directory: AcmeDirectory = document(&self.exchange(HttpMethod::Get, &self.directory_url, Vec::new())?)?;
        self.session.borrow_mut().directory = Some(directory.clone());
        Ok(directory)
    }

    fn nonce(&self) -> Answer<String> {
        if let Some(nonce) = self.session.borrow_mut().nonce.take() {
            return Ok(nonce);
        }
        self.exchange(HttpMethod::Head, &self.directory()?.new_nonce, Vec::new())?;
        self.session.borrow_mut().nonce.take().ok_or_else(|| AcmeClientError::Protocol("no nonce was given".into()))
    }

    /// Posts the payload (none for POST-as-GET) signed by the account `kid` names, or by `key`
    /// with its JWK embedded when there is no account yet; retries once on a stale nonce.
    fn post<Payload>(&self, url: &str, signer: Signer<'_>, payload: Option<&Payload>) -> Answer<DirectResponse>
    where
        Payload: Serialize,
    {
        let payload = payload.map(|payload| serde_json::to_value(payload).unwrap_or(Value::Null));
        for attempt in 0..2 {
            let mut protected = json!({ "alg": "ES256", "nonce": self.nonce()?, "url": url });
            let body = {
                let session = self.session.borrow();
                let key = match signer {
                    Signer::Embedded(key) => {
                        protected["jwk"] = jws::jwk(key);
                        key
                    }
                    Signer::Account(kid) => {
                        protected["kid"] = json!(kid);
                        session.keys.get(kid).ok_or(AcmeClientError::Refused(AcmeRefusal::AccountUnknown))?
                    }
                };
                jws::sign(key, &protected, payload.as_ref()).map_err(AcmeClientError::Protocol)?
            };
            let response = self.exchange(HttpMethod::Post, url, body)?;
            if response.status().code() < 400 {
                return Ok(response);
            }
            let problem: AcmeProblem = serde_json::from_slice(response.body())
                .map_err(|_| AcmeClientError::Protocol(format!("{}: {}", response.status().code(), response.text())))?;
            if attempt == 0 && problem.bad_nonce() {
                continue;
            }
            return Err(match problem.refusal() {
                Some(refusal) => AcmeClientError::Refused(refusal),
                None => AcmeClientError::Protocol(format!("{}: {}", problem.status, problem.detail)),
            });
        }
        Err(AcmeClientError::Protocol("the authority refused every nonce".into()))
    }

    fn read<Document>(&self, url: &str, account: &ClientAccount) -> Answer<Document>
    where
        Document: DeserializeOwned,
    {
        document(&self.post::<()>(url, Signer::Account(&account.0), None)?)
    }
}

#[derive(Clone, Copy)]
enum Signer<'key> {
    Embedded(&'key KeyPair),
    Account(&'key str),
}

/// Reads a JSON document.
fn document<Document>(response: &DirectResponse) -> Answer<Document>
where
    Document: DeserializeOwned,
{
    serde_json::from_slice(response.body())
        .map_err(|error| AcmeClientError::Protocol(format!("not the document: {error}")))
}

/// Reads the seconds a `Retry-After` header asks the client to wait.
fn retry_after(response: &DirectResponse) -> Option<Duration> {
    response.header("retry-after")?.trim().parse().ok().map(Duration::from_secs)
}

/// Reads the `Location` of a created resource.
fn location(response: &DirectResponse) -> Answer<String> {
    response.header("location").map(str::to_owned).ok_or_else(|| AcmeClientError::Protocol("no Location".into()))
}

impl<Transport> AcmeKeyAlg for AcmeClient<Transport> {
    type Key = KeyPair;

    fn key_new(&self) -> KeyPair {
        P256Codec.key_new()
    }
    fn key_thumbprint(&self, key: &KeyPair) -> String {
        P256Codec.key_thumbprint(key)
    }
    fn key_digest(&self, text: &str) -> String {
        P256Codec.key_digest(text)
    }
}

impl<Transport> AcmeAccountAlg for AcmeClient<Transport>
where
    Transport: AcmeTransport,
{
    type Key = KeyPair;
    type Account = ClientAccount;
    type Error = AcmeClientError;

    fn account_open(&mut self, key: &KeyPair) -> Answer<ClientAccount> {
        let url = self.directory()?.new_account;
        let response = self.post(&url, Signer::Embedded(key), Some(&json!({ "termsOfServiceAgreed": true })))?;
        let kid = location(&response)?;
        let copy =
            KeyPair::from_pem(&key.serialize_pem()).map_err(|error| AcmeClientError::Protocol(error.to_string()))?;
        self.session.borrow_mut().keys.insert(kid.clone(), copy);
        Ok(ClientAccount(kid))
    }
}

impl<Transport> AcmeOrderAlg for AcmeClient<Transport>
where
    Transport: AcmeTransport,
{
    type Account = ClientAccount;
    type Order = ClientOrder;
    type Error = AcmeClientError;

    fn order_place(&mut self, account: &ClientAccount, names: &[String]) -> Answer<ClientOrder> {
        let url = self.directory()?.new_order;
        let request = AcmeOrderRequest { identifiers: names.iter().map(|name| AcmeIdentifier::dns(name)).collect() };
        let response = self.post(&url, Signer::Account(&account.0), Some(&request))?;
        Ok(ClientOrder { url: location(&response)?, account: account.clone() })
    }

    fn order_challenges(&self, order: &ClientOrder) -> Answer<Vec<AcmeChallenge>> {
        let placed: AcmeOrderDocument = self.read(&order.url, &order.account)?;
        let mut challenges = Vec::new();
        for url in &placed.authorizations {
            let authorization: AcmeAuthorizationDocument = self.read(url, &order.account)?;
            // A name the account proved recently is still valid and needs no challenge.
            if authorization.status == "valid" {
                continue;
            }
            for offered in authorization.challenges {
                let kind = match offered.kind.as_str() {
                    "http-01" => AcmeChallengeKind::Http,
                    "dns-01" => AcmeChallengeKind::Dns,
                    _ => continue,
                };
                let challenge =
                    AcmeChallenge { name: authorization.identifier.value.clone(), kind, token: offered.token };
                self.session.borrow_mut().challenges.insert(challenge.clone(), offered.url);
                challenges.push(challenge);
            }
        }
        Ok(challenges)
    }

    fn challenge_check(&mut self, order: &ClientOrder, challenge: &AcmeChallenge) -> Answer<bool> {
        let url = self.session.borrow().challenges.get(challenge).cloned();
        let url = url.ok_or(AcmeClientError::Refused(AcmeRefusal::OrderUnknown))?;
        let response = self.post(&url, Signer::Account(&order.account.0), Some(&json!({})))?;
        let answered: AcmeChallengeDocument = document(&response)?;
        let checked = self.poll_until(&url, &order.account, (answered, retry_after(&response)), |checked| {
            checked.status != "pending" && checked.status != "processing"
        })?;
        if checked.status == "invalid" {
            let why = checked.error.map_or_else(|| "no reason given".to_owned(), |error| error.detail);
            self.session.borrow_mut().unproven = Some(format!("{} was not proven: {why}", challenge.name));
        }
        Ok(checked.status == "valid")
    }
}

impl<Transport> AcmeFinalizeAlg for AcmeClient<Transport>
where
    Transport: AcmeTransport,
{
    type Order = ClientOrder;
    type Request = CaRequest;
    type Certificate = ClientChain;
    type Error = AcmeClientError;

    /// Finalizes a ready order; an order whose check failed at the authority is answered with the
    /// authority's reason instead, since a failed check is final there.
    fn order_finalize(&mut self, order: &ClientOrder, request: &CaRequest) -> Answer<ClientChain> {
        let placed: AcmeOrderDocument = self.read(&order.url, &order.account)?;
        if placed.status == "invalid" {
            let why = self.session.borrow_mut().unproven.take().unwrap_or_else(|| "the order is invalid".to_owned());
            return Err(AcmeClientError::Protocol(why));
        }
        let payload = AcmeFinalizeRequest { csr: base64url(&request.0) };
        let response = self.post(&placed.finalize, Signer::Account(&order.account.0), Some(&payload))?;
        let finalized: AcmeOrderDocument = document(&response)?;
        let finalized = self.poll_until(&order.url, &order.account, (finalized, retry_after(&response)), |order| {
            order.status != "processing"
        })?;
        if finalized.status != "valid" {
            return Err(AcmeClientError::Protocol(format!("the order ended {}", finalized.status)));
        }
        let certificate =
            finalized.certificate.ok_or_else(|| AcmeClientError::Protocol("no certificate URL".into()))?;
        let pem = self.post::<()>(&certificate, Signer::Account(&order.account.0), None)?.text();
        ClientChain::from_pem(pem).ok_or_else(|| AcmeClientError::Protocol("the chain is not PEM".into()))
    }
}

impl<Transport> AcmeRefusalAlg for AcmeClient<Transport> {
    type Error = AcmeClientError;

    fn acme_refusal(&self, error: &AcmeClientError) -> Option<AcmeRefusal> {
        match error {
            AcmeClientError::Refused(refusal) => Some(refusal.clone()),
            AcmeClientError::Unreachable(_) | AcmeClientError::Protocol(_) => None,
        }
    }
}

impl<Transport> AcmeRequestAlg for AcmeClient<Transport> {
    type Key = KeyPair;
    type Request = CaRequest;

    fn request(&self, key: &KeyPair, names: &[String]) -> CaRequest {
        P256Codec.request(key, names)
    }
}

impl<Transport> AcmeCertificateAlg for AcmeClient<Transport> {
    type Certificate = ClientChain;

    fn certificate_names(&self, certificate: &ClientChain) -> Vec<String> {
        P256Codec.certificate_names(&certificate.leaf)
    }
    fn certificate_expires(&self, certificate: &ClientChain) -> u64 {
        P256Codec.certificate_expires(&certificate.leaf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AcmeDirect, AcmeServer};
    use aluxweb_acme_ca::AcmeCa;
    use aluxweb_acme_sim::SimNames;
    use anyhow::{Result, ensure};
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
    fn the_server_refuses_a_replayed_or_forged_request() -> Result<()> {
        let names = SimNames::default();
        let (_, client) = client(&names)?;
        let key = client.key_new();
        let url = client.directory()?.new_account;
        let protected = json!({ "alg": "ES256", "nonce": client.nonce()?, "url": url, "jwk": jws::jwk(&key) });
        let body = jws::sign(&key, &protected, Some(&json!({}))).map_err(anyhow::Error::msg)?;
        let sent = client.transport.exchange(HttpMethod::Post, &url, body.clone()).map_err(anyhow::Error::msg)?;
        ensure!(sent.status().code() == 201, "a fresh request did not open an account: {}", sent.text());
        let replayed = client.transport.exchange(HttpMethod::Post, &url, body).map_err(anyhow::Error::msg)?;
        ensure!(replayed.status().code() == 400 && replayed.text().contains("badNonce"), "a replay passed");

        let nonce = replayed.header("replay-nonce").unwrap_or_default().to_owned();
        let protected = json!({ "alg": "ES256", "nonce": nonce, "url": url, "jwk": jws::jwk(&key) });
        let body = jws::sign(&client.key_new(), &protected, Some(&json!({}))).map_err(anyhow::Error::msg)?;
        let forged = client.transport.exchange(HttpMethod::Post, &url, body).map_err(anyhow::Error::msg)?;
        ensure!(forged.status().code() == 401, "a request signed by another key passed: {}", forged.text());
        Ok(())
    }
}
