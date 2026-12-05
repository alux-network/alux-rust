# aluxweb-acme-server

Hosts an ACME certificate authority over HTTP: the `aluxweb-acme-http` surface over an `aluxweb-acme-ca` authority, proving names with real HTTP-01 checks.

| Path | Answer |
| --- | --- |
| `/directory` and the ACME resources it names | RFC 8555 |
| `/root.pem` | The authority's certificate; trust it to accept what it signs |

The authority's certificate and key are kept in `ACME_DATA_DIR` (`ca.pem`, `ca-key.pem`, the key mode 0600), so the trusted root survives restarts. With `ACME_ZONES`, its certificate constrains the authority to those zones and it signs names only in them; without, it signs any name, so trust its root only on development machines.

An HTTP-01 check fetches `http://{name}/.well-known/acme-challenge/{token}` and compares the body with the key authorization. With `ACME_CHALLENGE_ADDRESS`, every check connects to that address and asks for the name in `Host`, for names such as `*.localhost` that one local server answers.

| Variable | Default | Meaning |
| --- | --- | --- |
| `ACME_BIND` | `127.0.0.1:14000` | Listening address |
| `ACME_BASE_URL` | `http://{ACME_BIND}` | URL clients reach the surface at |
| `ACME_DATA_DIR` | `data/acme` | Where the authority is kept |
| `ACME_NAME` | `ACME development CA` | The authority's name |
| `ACME_ZONES` | none (any name) | Comma-separated zones it certifies names in |
| `ACME_VALIDITY_DAYS` | `90` | Validity of a signed certificate |
| `ACME_CHALLENGE_ADDRESS` | none | One address every HTTP-01 check goes to |
| `ACME_CHALLENGE_PORT` | `80` | Port a name is checked at without a challenge address |

Trust the root, for example on Arch Linux, with the server on its default address:

```sh
curl -o acme-dev-ca.pem http://127.0.0.1:14000/root.pem
sudo trust anchor acme-dev-ca.pem
```

Accounts and orders live in memory; a restart forgets them, and clients open their account again.

TODO: DNS-01 checks.
