use crate::{
    AcmeAccountDocument, AcmeAuthorizationDocument, AcmeChallengeDocument, AcmeDirectory, AcmeHeaders,
    AcmeOrderDocument, AcmeProblem,
};
use alux_ext::ext;
use alux_http::{HttpApiAlg, http};

/// Answers ACME's requests: the meaning an HTTP surface serves.
pub trait AcmeServeAlg {
    /// Returns a nonce no request has used yet.
    fn acme_nonce(&self) -> String;
    /// Returns the directory.
    fn acme_directory(&self) -> AcmeDirectory;
    /// Performs the JWS-signed request for the resource, and returns the resource's document with
    /// its location when the answer names one.
    ///
    /// # Errors
    /// Returns the problem the request ended in: an unreadable, replayed or forged JWS, or the
    /// authority's refusal.
    fn acme_signed(&self, resource: AcmeResource, jws: &[u8]) -> Result<AcmeSigned, AcmeProblem>;
}

/// Answers ACME's requests over HTTP, every answer carrying a fresh nonce.
#[ext(name = AcmeAnswerExt)]
pub impl<This> This
where
    This: AcmeServeAlg,
{
    /// Returns the headers of an answer that locates `location`.
    fn acme_headers(&self, location: Option<String>) -> AcmeHeaders {
        AcmeHeaders { replay_nonce: self.acme_nonce(), location, cache_control: "no-store".to_owned() }
    }

    /// Performs the signed request and returns the document `pick` expects, with its headers.
    fn acme_answer<Document>(
        &self,
        resource: AcmeResource,
        jws: &[u8],
        pick: fn(AcmeDocument) -> Option<Document>,
    ) -> (AcmeHeaders, Result<Document, AcmeProblem>) {
        match self.acme_signed(resource, jws) {
            Ok(AcmeSigned { location, document }) => {
                let picked = pick(document)
                    .ok_or_else(|| AcmeProblem::new(500, "serverInternal", "the resource answered another document"));
                (self.acme_headers(location), picked)
            }
            Err(problem) => (self.acme_headers(None), Err(problem)),
        }
    }
}

/// Derives the operations ACME's HTTP surface reaches.
#[ext(name = AcmeOperationExt, defunc)]
pub impl<This> This
where
    This: AcmeServeAlg + Sync,
{
    /// Returns the directory.
    async fn acme_directory_read(&self) -> (AcmeHeaders, AcmeDirectory) {
        (self.acme_headers(None), self.acme_directory())
    }

    /// Hands out a fresh nonce.
    async fn acme_nonce_read(&self) -> (AcmeHeaders, ()) {
        (self.acme_headers(None), ())
    }

    /// Opens the account of the key whose JWK signs.
    async fn acme_account_new(&self, jws: Vec<u8>) -> (AcmeHeaders, Result<AcmeAccountDocument, AcmeProblem>) {
        self.acme_answer(AcmeResource::NewAccount, &jws, |document| match document {
            AcmeDocument::Account(account) => Some(account),
            _ => None,
        })
    }

    /// Places an order.
    async fn acme_order_new(&self, jws: Vec<u8>) -> (AcmeHeaders, Result<AcmeOrderDocument, AcmeProblem>) {
        self.acme_answer(AcmeResource::NewOrder, &jws, order)
    }

    /// Reads an order.
    async fn acme_order_read(
        &self,
        order_id: usize,
        jws: Vec<u8>,
    ) -> (AcmeHeaders, Result<AcmeOrderDocument, AcmeProblem>) {
        self.acme_answer(AcmeResource::Order(order_id), &jws, order)
    }

    /// Certifies the order's request.
    async fn acme_order_finalize(
        &self,
        order_id: usize,
        jws: Vec<u8>,
    ) -> (AcmeHeaders, Result<AcmeOrderDocument, AcmeProblem>) {
        self.acme_answer(AcmeResource::Finalize(order_id), &jws, order)
    }

    /// Reads one name's authorization.
    async fn acme_authorization_read(
        &self,
        authorization: usize,
        jws: Vec<u8>,
    ) -> (AcmeHeaders, Result<AcmeAuthorizationDocument, AcmeProblem>) {
        self.acme_answer(AcmeResource::Authorization(authorization), &jws, |document| match document {
            AcmeDocument::Authorization(authorization) => Some(authorization),
            _ => None,
        })
    }

    /// Checks a challenge now.
    async fn acme_challenge_check(
        &self,
        challenge: usize,
        jws: Vec<u8>,
    ) -> (AcmeHeaders, Result<AcmeChallengeDocument, AcmeProblem>) {
        self.acme_answer(AcmeResource::Challenge(challenge), &jws, |document| match document {
            AcmeDocument::Challenge(challenge) => Some(challenge),
            _ => None,
        })
    }

    /// Reads a certificate chain as PEM.
    async fn acme_certificate_read(
        &self,
        certificate: usize,
        jws: Vec<u8>,
    ) -> (AcmeHeaders, Result<String, AcmeProblem>) {
        self.acme_answer(AcmeResource::Certificate(certificate), &jws, |document| match document {
            AcmeDocument::Chain(chain) => Some(chain),
            _ => None,
        })
    }
}

/// Declares ACME's HTTP surface, relative to where it is served.
#[ext(name = AcmeHttpApiExt, defunc(via = http))]
pub impl<This> This
where
    This: HttpApiAlg,
{
    /// Composes the directory, nonces, and every signed resource; a created account or order
    /// answers 201 with its `Location`.
    fn acme_http_api<Alg>(&self) {
        self.routes()
            .get("/directory", self.op(Alg::acme_directory_read).out_headers::<AcmeHeaders>().json())
            .head("/nonce", self.op(Alg::acme_nonce_read).out_headers::<AcmeHeaders>().empty())
            .get("/nonce", self.op(Alg::acme_nonce_read).out_headers::<AcmeHeaders>().empty())
            .post(
                "/new-account",
                self.op(Alg::acme_account_new)
                    .raw_body::<Vec<u8>>()
                    .out_headers::<AcmeHeaders>()
                    .result()
                    .status::<201>()
                    .json(),
            )
            .post(
                "/new-order",
                self.op(Alg::acme_order_new)
                    .raw_body::<Vec<u8>>()
                    .out_headers::<AcmeHeaders>()
                    .result()
                    .status::<201>()
                    .json(),
            )
            .post(
                "/order/:order_id",
                self.op(Alg::acme_order_read)
                    .path::<usize>()
                    .raw_body::<Vec<u8>>()
                    .out_headers::<AcmeHeaders>()
                    .result()
                    .json(),
            )
            .post(
                "/order/:order_id/finalize",
                self.op(Alg::acme_order_finalize)
                    .path::<usize>()
                    .raw_body::<Vec<u8>>()
                    .out_headers::<AcmeHeaders>()
                    .result()
                    .json(),
            )
            .post(
                "/authz/:authorization",
                self.op(Alg::acme_authorization_read)
                    .path::<usize>()
                    .raw_body::<Vec<u8>>()
                    .out_headers::<AcmeHeaders>()
                    .result()
                    .json(),
            )
            .post(
                "/challenge/:challenge",
                self.op(Alg::acme_challenge_check)
                    .path::<usize>()
                    .raw_body::<Vec<u8>>()
                    .out_headers::<AcmeHeaders>()
                    .result()
                    .json(),
            )
            .post(
                "/cert/:certificate",
                self.op(Alg::acme_certificate_read)
                    .path::<usize>()
                    .raw_body::<Vec<u8>>()
                    .out_headers::<AcmeHeaders>()
                    .result()
                    .text(),
            )
    }
}

/// Picks an order document.
fn order(document: AcmeDocument) -> Option<AcmeOrderDocument> {
    match document {
        AcmeDocument::Order(order) => Some(order),
        _ => None,
    }
}

/// Names the resource a signed request is for, as its URL does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcmeResource {
    /// `new-account`.
    NewAccount,
    /// `new-order`.
    NewOrder,
    /// `order/{id}`.
    Order(usize),
    /// `order/{id}/finalize`.
    Finalize(usize),
    /// `authz/{id}`.
    Authorization(usize),
    /// `challenge/{id}`.
    Challenge(usize),
    /// `cert/{id}`.
    Certificate(usize),
}

/// Answers a signed request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcmeSigned {
    /// Locates the created or named resource.
    pub location: Option<String>,
    /// Describes it.
    pub document: AcmeDocument,
}

/// Holds what a signed request answers with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AcmeDocument {
    /// An account.
    Account(AcmeAccountDocument),
    /// An order.
    Order(AcmeOrderDocument),
    /// A name's authorization.
    Authorization(AcmeAuthorizationDocument),
    /// A checked challenge.
    Challenge(AcmeChallengeDocument),
    /// A certificate chain as PEM.
    Chain(String),
}
