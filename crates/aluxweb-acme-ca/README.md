# aluxweb-acme-ca

An ACME certificate authority over P-256 keys.

[`AcmeCa`] interprets the `aluxweb-acme` algebras directly: it opens accounts, places orders, checks challenges against what its evidence observes, and signs certificates with a CA key whose certificate is constrained to the CA's zones, so even a leaked CA key certifies nothing outside them. [`P256Codec`] holds the key, request and certificate vocabulary an authority and a client share.
