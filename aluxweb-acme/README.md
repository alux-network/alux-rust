# aluxweb-acme

Certificate issuance as the ACME protocol (RFC 8555) means it.

An account is a key. An order asks for one certificate naming a set of DNS names. The issuer answers with challenges; each is met when the name presents an answer bound to the account's key, over HTTP or in DNS. Once every name is proven, the order is finalized with a certificate request, and the issuer certifies the request's key for exactly those names.

The same algebras describe both sides: a certificate authority interprets them directly, and a client interprets them by asking a remote authority.

| Algebra | Introduces | Eliminates |
| --- | --- | --- |
| `AcmeKeyAlg` | `key_new` | `key_thumbprint`, `key_digest` |
| `AcmeAccountAlg` | `account_open` (an account is the key that signs for it) | |
| `AcmeOrderAlg` | `order_place` | `order_challenges`, `challenge_check` |
| `AcmeFinalizeAlg` | `order_finalize` (a certificate, once every name is proven) | |
| `AcmeRequestAlg` | `request` (a key asked to be certified for names) | |
| `AcmeCertificateAlg` | | `certificate_names`, `certificate_expires` |
| `AcmeRefusalAlg` | | `acme_refusal` (an issuer failure as an `AcmeRefusal`) |
| `AcmePresentAlg` | `present`, `withdraw` (what a name holder publishes) | |
| `AcmeHeldAlg` | `hold` (the certificate and key served for a name) | `held` |
| `AcmeEvidenceAlg` | | `presented` (what an issuer observes at a name) |

| Extension | Meaning |
| --- | --- |
| `AcmeAnswerExt::thumbprint_answer`, `challenge_answer` | The key authorization `token.thumbprint` served over HTTP (`http-01`), or its digest as DNS text (`dns-01`) |
| `AcmeMaintainExt::acme_maintain` | For each defined name with no certificate or one expiring within the renewal window: obtain one for a new key and hold it; report each attempt, a failure stopping no other name |
| `AcmeObtainExt::acme_obtain` | The client procedure: open the account, order, present one answer per name for as long as its check takes, finalize |

## Laws

`AcmeIssueLaws::acme_issue_laws`, behind the `laws` feature, holds for every issuer:

- proving each name with one challenge of either kind certifies the request's key for exactly those names, and the holder presents nothing afterwards;
- an order is not finalized before its names are proven, nor for a request naming other names, nor through an answer bound to another key;
- a name outside the issuer's zones is refused when ordered.

`AcmeMaintainLaws::acme_maintain_laws` holds for every issuer and store: a first pass certifies every certifiable defined name beyond the window and reports a refused one without stopping the rest, a second pass obtains nothing, each is renewed once the window reaches its expiry, and an undefined name is never touched.

The laws run against `aluxweb-acme-sim` (numbered keys, a reversed-text digest) and `aluxweb-acme-ca` (P-256 keys, RFC 7638 thumbprints, SHA-256 digests, certificates signed by a CA whose certificate is name-constrained to its zones).

`aluxweb-acme-http` declares ACME's HTTP surface as an `alux-http` program (`acme_http_api`) whose operations answer through one capability, `AcmeServeAlg`; `AcmeServer` interprets it for an `AcmeCa` (JWS with ES256, nonces, `kid` accounts), so any `alux-http` interpreter serves the authority. `AcmeClient` interprets the algebras by asking a server through an `AcmeTransport`, and `AcmeDirect` carries its requests to the program in process, so the issue and maintain laws also run against a client over the served program.

TODO: `alux-http` writes a failure as `text/plain` and a `.text()` body as `text/plain`; ACME names `application/problem+json` and `application/pem-certificate-chain`, which needs a content type per output in `alux-http`.
