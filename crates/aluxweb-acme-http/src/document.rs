use alux_http::{HttpErrorAlg, HttpStatus, NamedValuesAlg};
use alux_shape::Shape;
use aluxweb_acme::AcmeRefusal;
use serde::{Deserialize, Serialize};

/// Prefixes every ACME error type.
const ERROR: &str = "urn:ietf:params:acme:error:";

/// Locates the resources a client starts from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Shape)]
#[serde(rename_all = "camelCase")]
pub struct AcmeDirectory {
    /// Hands out a fresh nonce.
    pub new_nonce: String,
    /// Opens the account of the key that signs.
    pub new_account: String,
    /// Places an order.
    pub new_order: String,
}

/// Describes an account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct AcmeAccountDocument {
    /// Is `valid` for an open account.
    pub status: String,
}

/// Names a DNS name an order asks for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct AcmeIdentifier {
    /// Is `dns`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Holds the name.
    pub value: String,
}

/// Asks for a certificate for some names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct AcmeOrderRequest {
    /// Names what to certify.
    pub identifiers: Vec<AcmeIdentifier>,
}

/// Describes an order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct AcmeOrderDocument {
    /// Is `pending` until every name is proven, then `ready`, then `valid` once certified.
    pub status: String,
    /// Names what the order certifies.
    pub identifiers: Vec<AcmeIdentifier>,
    /// Locates one authorization per name.
    pub authorizations: Vec<String>,
    /// Locates where the certificate request goes.
    pub finalize: String,
    /// Locates the certificate chain, once certified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certificate: Option<String>,
}

/// Carries a certificate request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct AcmeFinalizeRequest {
    /// Holds the PKCS #10 request as unpadded URL-safe base64 of its DER.
    pub csr: String,
}

/// Describes the proof of one name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct AcmeAuthorizationDocument {
    /// Is `valid` once the name is proven, and `pending` before.
    pub status: String,
    /// Names the name.
    pub identifier: AcmeIdentifier,
    /// Lists the ways to prove it.
    pub challenges: Vec<AcmeChallengeDocument>,
}

/// Describes one way to prove a name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct AcmeChallengeDocument {
    /// Is `http-01` or `dns-01`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Locates where the client asks for the check.
    pub url: String,
    /// Distinguishes the challenge; challenge types that need none, such as `dns-persist-01`,
    /// carry none.
    #[serde(default)]
    pub token: String,
    /// Is `pending`, `processing` while checked, `valid` once met, or `invalid` when a check
    /// found no answer.
    pub status: String,
    /// Says why the check failed, once `invalid`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<AcmeProblem>,
}

/// States the headers every ACME answer carries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct AcmeHeaders {
    /// Holds a nonce for the client's next request.
    pub replay_nonce: String,
    /// Locates the created or named resource.
    pub location: Option<String>,
    /// Keeps answers out of caches.
    pub cache_control: String,
}

impl NamedValuesAlg for AcmeHeaders {}

/// States a failed request as an RFC 7807 problem document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct AcmeProblem {
    /// Names the ACME error type.
    #[serde(rename = "type")]
    pub kind: String,
    /// Explains it to a person.
    #[serde(default)]
    pub detail: String,
    /// Repeats the HTTP status.
    #[serde(default)]
    pub status: u16,
    /// Names the identifier at fault, when there is one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subproblems: Vec<AcmeSubproblem>,
}

/// Names the identifier a problem is about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct AcmeSubproblem {
    /// Names the ACME error type.
    #[serde(rename = "type")]
    pub kind: String,
    /// Names the identifier.
    pub identifier: AcmeIdentifier,
}

impl AcmeIdentifier {
    /// Names a DNS name.
    #[must_use]
    pub fn dns(name: &str) -> Self {
        Self { kind: "dns".to_owned(), value: name.to_owned() }
    }
}

impl AcmeProblem {
    /// Describes a failure that is not one of the issuer's refusals.
    #[must_use]
    pub fn new(status: u16, kind: &str, detail: impl Into<String>) -> Self {
        Self { kind: format!("{ERROR}{kind}"), detail: detail.into(), status, subproblems: Vec::new() }
    }

    /// Spells an issuer's refusal in ACME's error types; [`refusal`](Self::refusal) reads it back.
    #[must_use]
    pub fn refused(refusal: &AcmeRefusal) -> Self {
        let named = |status, kind: &str, detail: &str, name: &str| Self {
            subproblems: vec![AcmeSubproblem { kind: format!("{ERROR}{kind}"), identifier: AcmeIdentifier::dns(name) }],
            ..Self::new(status, kind, format!("{detail} {name}"))
        };
        match refusal {
            AcmeRefusal::AccountUnknown => Self::new(400, "accountDoesNotExist", "no account has this key"),
            AcmeRefusal::OrderUnknown => Self::new(404, "malformed", "no such resource of this account"),
            AcmeRefusal::NameRejected(name) => {
                named(400, "rejectedIdentifier", "this authority does not certify", name)
            }
            AcmeRefusal::Unproven(name) => named(403, "orderNotReady", "control is not proven for", name),
            AcmeRefusal::RequestMismatch => Self::new(400, "badCSR", "the request names other names than the order"),
            AcmeRefusal::RequestMalformed => Self::new(422, "badCSR", "the request cannot be read"),
        }
    }

    /// Reads the refusal the problem spells, if it spells one.
    #[must_use]
    pub fn refusal(&self) -> Option<AcmeRefusal> {
        let kind = self.kind.strip_prefix(ERROR)?;
        let name = || self.subproblems.first().map(|subproblem| subproblem.identifier.value.clone());
        Some(match (kind, self.status) {
            ("accountDoesNotExist", _) => AcmeRefusal::AccountUnknown,
            ("malformed", 404) => AcmeRefusal::OrderUnknown,
            ("rejectedIdentifier", _) => AcmeRefusal::NameRejected(name()?),
            ("orderNotReady", _) => AcmeRefusal::Unproven(name()?),
            ("badCSR", 422) => AcmeRefusal::RequestMalformed,
            ("badCSR", _) => AcmeRefusal::RequestMismatch,
            _ => return None,
        })
    }

    /// Tells whether the problem is a stale or unknown nonce, which a client retries.
    #[must_use]
    pub fn bad_nonce(&self) -> bool {
        self.kind == format!("{ERROR}badNonce")
    }
}

impl HttpErrorAlg for AcmeProblem {
    const HTTP_STATUSES: &'static [HttpStatus] = &[
        HttpStatus::BAD_REQUEST,
        HttpStatus::new(401),
        HttpStatus::new(403),
        HttpStatus::NOT_FOUND,
        HttpStatus::new(422),
        HttpStatus::new(500),
    ];

    fn http_status(&self) -> HttpStatus {
        HttpStatus::new(self.status)
    }

    /// Returns the problem document as JSON.
    fn http_message(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{Result, ensure};

    #[test]
    fn an_authorization_reads_with_challenges_that_carry_no_token() -> Result<()> {
        let offered = r#"{
            "status": "pending",
            "identifier": { "type": "dns", "value": "a.example" },
            "challenges": [
                { "type": "http-01", "url": "https://ca.example/c/1", "token": "t1", "status": "pending" },
                { "type": "dns-persist-01", "url": "https://ca.example/c/2", "status": "pending", "issuer-domain-names": ["ca.example"] }
            ]
        }"#;
        let authorization: AcmeAuthorizationDocument = serde_json::from_str(offered)?;
        ensure!(authorization.challenges.len() == 2, "a challenge was lost");
        ensure!(authorization.challenges[0].token == "t1", "the http-01 token was lost");
        Ok(())
    }
}
