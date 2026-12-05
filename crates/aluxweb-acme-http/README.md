# aluxweb-acme-http

ACME (RFC 8555) over HTTP.

[`AcmeHttpApiExt::acme_http_api`] declares the protocol's surface as an `alux-http` program: the directory, nonces, and the JWS-signed POSTs that open accounts, place and read orders, read authorizations, check challenges, finalize orders and fetch certificate chains. Its operations ([`AcmeOperationExt`]) answer through one capability, [`AcmeServeAlg`], and give every answer a fresh nonce. [`AcmeServer`] interprets that capability for an [`AcmeCa`](aluxweb_acme_ca::AcmeCa), so any `alux-http` interpreter serves the authority.

[`AcmeClient`] speaks the protocol through an [`AcmeTransport`] and interprets the `aluxweb-acme` algebras by doing so: the issue and maintain laws hold for a client exactly as for the authority it reaches. [`AcmeDirect`] carries a client's requests to the program in the same process.
