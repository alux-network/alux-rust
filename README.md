# ALUX Rust

[![Build and Test][ga-badge]][ga-url]
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Reusable Design by Meaning infrastructure for typed programs and their interpreters.

ALUX expects many independently published specification crates. This workspace provides the common
operation and interface-program vocabulary without centralizing their domain algebras. Each crate has
one role: it either defines a meaning, or interprets that meaning for a particular purpose.

A program is written with specifications alone; an interpreter is chosen only where the program runs, so one program can be served, documented, and tested by different interpreters without changing it.

Specifications here are ordinary Rust: traits, extension methods over them, and plain values. A program you write is the same kind of thing, so a program and a specification compose as any Rust code does, flatly, with new capabilities and new interpreters added beside the existing ones rather than into them.

`alux-ext` is not needed for any of that; it removes boilerplate. `#[ext]` turns an extension method into an operation value an interpreter can read, carrying its context, its named arguments, and its output, a value you could also write by hand. Specifications use it for that, and it depends on none of them.

| Crate | | Responsibility |
| --- | --- | --- |
| [`alux-ext`](alux-ext)<br>[`alux-ext-macros`](macros/alux-ext-macros) | [![crates.io][v-ext]][c-ext] [![docs.rs][d-ext]][r-ext]<br>[![crates.io][v-macros]][c-macros] [![docs.rs][d-macros]][r-macros] | First-order operations and context handles<br>The `ext` attribute and its macros |

## Specifications

What a surface means, with no interpreter in it. Each depends on `alux-ext` and, when it is stated over another specification, on that one, which is listed before it: `alux-cli` reads its products and sums from `alux-shape`, and `alux-sdk` traverses with `alux-traversable`. They sit at the top level of the repository. The attribute or derive that goes with one is a separate crate, because a procedural macro has to be, and those live under [`macros/`](macros).

| Crate | | Responsibility |
| --- | --- | --- |
| [`alux-shape`](alux-shape)<br>[`alux-shape-macros`](macros/alux-shape-macros) | [![crates.io][v-shape]][c-shape] [![docs.rs][d-shape]][r-shape]<br>[![crates.io][v-shape-macros]][c-shape-macros] [![docs.rs][d-shape-macros]][r-shape-macros] | Data shapes, no encoder<br>The derive reading one out of a layout |
| [`alux-traversable`](alux-traversable) | [![crates.io][v-trav]][c-trav] [![docs.rs][d-trav]][r-trav] | `traverse` over `Option` and iterators |
| [`alux-sdk`](alux-sdk)<br>[`alux-sdk-macros`](macros/alux-sdk-macros) | [![crates.io][v-sdk]][c-sdk] [![docs.rs][d-sdk]][r-sdk]<br>[![crates.io][v-sdk-macros]][c-sdk-macros] [![docs.rs][d-sdk-macros]][r-sdk-macros] | Transformations kept as expressions<br>The macros it exports |
| [`alux-http`](alux-http) | [![crates.io][v-http]][c-http] [![docs.rs][d-http]][r-http] | HTTP programs and server, no web framework |
| [`alux-jsonrpc`](alux-jsonrpc) | [![crates.io][v-rpc]][c-rpc] [![docs.rs][d-rpc]][r-rpc] | JSON-RPC programs, no RPC framework |
| [`alux-cli`](alux-cli) | [![crates.io][v-cli]][c-cli] [![docs.rs][d-cli]][r-cli] | Command-line programs, no parser framework |
| [`alux-bench`](alux-bench) | [![crates.io][v-bench]][c-bench] [![docs.rs][d-bench]][r-bench] | What a benchmark measures, no harness |
| [`alux-laws`](alux-laws) | [![crates.io][v-laws]][c-laws] [![docs.rs][d-laws]][r-laws] | Law suites as programs, no runner |
| [`alux-source`](alux-source) | [![crates.io][v-source]][c-source] [![docs.rs][d-source]][r-source] | What Rust source declares, no parser |

### Web

What a web service speaks and serves: encodings, origins, WebSocket, Web Push, HTTP calls, access, gates, prebuilt sites, rate limits and certificate issuance.

| Crate | | Responsibility |
| --- | --- | --- |
| [`aluxweb-encoding`](aluxweb-encoding) | [![crates.io][v-encoding]][c-encoding] [![docs.rs][d-encoding]][r-encoding] | base64, base64url, percent-encoding<br>no codec library |
| [`aluxweb-origin`](aluxweb-origin) | [![crates.io][v-origin]][c-origin] [![docs.rs][d-origin]][r-origin] | Web origins, RFC 6454 |
| [`aluxweb-ws`](aluxweb-ws) | [![crates.io][v-ws]][c-ws] [![docs.rs][d-ws]][r-ws] | The WebSocket protocol, no I/O |
| [`aluxweb-webpush`](aluxweb-webpush) | [![crates.io][v-webpush]][c-webpush] [![docs.rs][d-webpush]][r-webpush] | Web Push encryption and VAPID<br>no crypto library |
| [`aluxweb-push`](aluxweb-push) | [![crates.io][v-push]][c-push] [![docs.rs][d-push]][r-push] | Push subscriptions and notifying them<br>no push service |
| [`aluxweb-httpcall`](aluxweb-httpcall) | [![crates.io][v-httpcall]][c-httpcall] [![docs.rs][d-httpcall]][r-httpcall] | An HTTP call as a value, no client |
| [`aluxweb-auth`](aluxweb-auth) | [![crates.io][v-auth]][c-auth] [![docs.rs][d-auth]][r-auth] | Authentication and authorization<br>no credential store |
| [`aluxweb-proxy`](aluxweb-proxy) | [![crates.io][v-proxy]][c-proxy] [![docs.rs][d-proxy]][r-proxy] | A gate in front of a service, no server |
| [`aluxweb-webroot`](aluxweb-webroot) | [![crates.io][v-webroot]][c-webroot] [![docs.rs][d-webroot]][r-webroot] | A site built ahead of time, as files<br>no file system |
| [`aluxweb-ratelimit`](aluxweb-ratelimit) | [![crates.io][v-ratelimit]][c-ratelimit] [![docs.rs][d-ratelimit]][r-ratelimit] | How often each key may act<br>no clock or store |
| [`aluxweb-acme`](aluxweb-acme) | [![crates.io][v-acme]][c-acme] [![docs.rs][d-acme]][r-acme] | Certificate issuance as ACME means it<br>no cryptography or network |

### Databases

What a database holds and how it changes: schemas, queries over shaped tables, and migrations.

| Crate | | Responsibility |
| --- | --- | --- |
| [`aluxdb-schema`](aluxdb-schema) | [![crates.io][v-schema]][c-schema] [![docs.rs][d-schema]][r-schema] | Relational database schemas, no database |
| [`aluxdb-query`](aluxdb-query) | [![crates.io][v-query]][c-query] [![docs.rs][d-query]][r-query] | Querying shaped tables, no store |
| [`aluxdb-migration`](aluxdb-migration) | [![crates.io][v-migration]][c-migration] [![docs.rs][d-migration]][r-migration] | Migrations applied once and in order<br>no database |

## Interpretations

These crates are interpreters, or implementations, of the specifications above. They consume a
specification and interpret its meaning for a concrete target, such as a web framework, a document,
or a client. Each is published separately under [`crates/`](crates), so specifications can be used
without any particular interpreter and the same specification can have several implementations.

### Of an HTTP program

Framework-backed execution:

| Crate | | Interprets a program as |
| --- | --- | --- |
| [`alux-http-axum`](crates/alux-http-axum) | [![crates.io][v-axum]][c-axum] [![docs.rs][d-axum]][r-axum] | executable [axum](https://docs.rs/axum) routes |
| [`alux-http-actix`](crates/alux-http-actix) | [![crates.io][v-actix]][c-actix] [![docs.rs][d-actix]][r-actix] | executable [Actix Web](https://docs.rs/actix-web) routes |
| [`alux-http-rocket`](crates/alux-http-rocket) | [![crates.io][v-rocket]][c-rocket] [![docs.rs][d-rocket]][r-rocket] | executable [Rocket](https://docs.rs/rocket) routes |
| [`alux-http-warp`](crates/alux-http-warp) | [![crates.io][v-warp]][c-warp] [![docs.rs][d-warp]][r-warp] | executable [warp](https://docs.rs/warp) filters |
| [`alux-http-poem`](crates/alux-http-poem) | [![crates.io][v-poem]][c-poem] [![docs.rs][d-poem]][r-poem] | executable [Poem](https://docs.rs/poem) routes |
| [`alux-http-salvo`](crates/alux-http-salvo) | [![crates.io][v-salvo]][c-salvo] [![docs.rs][d-salvo]][r-salvo] | executable [Salvo](https://docs.rs/salvo) routes |

Framework-free execution:

| Crate | | Interprets a program as |
| --- | --- | --- |
| [`alux-http-hyper`](crates/alux-http-hyper) | [![crates.io][v-hyper]][c-hyper] [![docs.rs][d-hyper]][r-hyper] | a [hyper](https://docs.rs/hyper) service around the direct interpretation |
| [`alux-http-direct`](crates/alux-http-direct) | [![crates.io][v-http-direct]][c-http-direct] [![docs.rs][d-http-direct]][r-http-direct] | direct request and response handling |

Documentation and clients:

| Crate | | Interprets a program as |
| --- | --- | --- |
| [`alux-http-typescript`](crates/alux-http-typescript) | [![crates.io][v-http-ts]][c-http-ts] [![docs.rs][d-http-ts]][r-http-ts] | a TypeScript client module |
| [`alux-http-openapi`](crates/alux-http-openapi) | [![crates.io][v-openapi]][c-openapi] [![docs.rs][d-openapi]][r-openapi] | an OpenAPI document |
| [`alux-http-text`](crates/alux-http-text) | [![crates.io][v-text]][c-text] [![docs.rs][d-text]][r-text] | documentation or metadata |

Shared HTTP support:

| Crate | | Provides |
| --- | --- | --- |
| [`alux-http-parts`](crates/alux-http-parts) | [![crates.io][v-parts]][c-parts] [![docs.rs][d-parts]][r-parts] | shared multipart reading |
| [`alux-http-conformance`](crates/alux-http-conformance) | [![crates.io][v-conformance]][c-conformance] [![docs.rs][d-conformance]][r-conformance] | shared HTTP scenarios |

### Of a JSON-RPC program

| Crate | | Interprets a program as |
| --- | --- | --- |
| [`alux-jsonrpc-typescript`](crates/alux-jsonrpc-typescript) | [![crates.io][v-rpc-ts]][c-rpc-ts] [![docs.rs][d-rpc-ts]][r-rpc-ts] | a TypeScript client module |
| [`alux-jsonrpc-jsonrpsee`](crates/alux-jsonrpc-jsonrpsee) | [![crates.io][v-rpsee]][c-rpsee] [![docs.rs][d-rpsee]][r-rpsee] | [jsonrpsee](https://docs.rs/jsonrpsee) `Methods` |
| [`alux-jsonrpc-direct`](crates/alux-jsonrpc-direct) | [![crates.io][v-rpc-direct]][c-rpc-direct] [![docs.rs][d-rpc-direct]][r-rpc-direct] | a message handler, no framework |

### Of a command-line program

| Crate | | Interprets a program as |
| --- | --- | --- |
| [`alux-cli-direct`](crates/alux-cli-direct) | [![crates.io][v-cli-direct]][c-cli-direct] [![docs.rs][d-cli-direct]][r-cli-direct] | a command line, parsed with no framework |
| [`alux-cli-clap`](crates/alux-cli-clap) | [![crates.io][v-cli-clap]][c-cli-clap] [![docs.rs][d-cli-clap]][r-cli-clap] | a [clap](https://docs.rs/clap) command |
| [`alux-cli-multicall`](crates/alux-cli-multicall) | [![crates.io][v-cli-multicall]][c-cli-multicall] [![docs.rs][d-cli-multicall]][r-cli-multicall] | one executable answering to each command's name |

### Of a data shape

| Crate | | Interprets a shape as |
| --- | --- | --- |
| [`alux-shape-rust`](crates/alux-shape-rust) | [![crates.io][v-shape-rust]][c-shape-rust] [![docs.rs][d-shape-rust]][r-shape-rust] | a Rust layout |
| [`alux-shape-typescript`](crates/alux-shape-typescript) | [![crates.io][v-shape-ts]][c-shape-ts] [![docs.rs][d-shape-ts]][r-shape-ts] | TypeScript declarations |
| [`alux-shape-json`](crates/alux-shape-json) | [![crates.io][v-shape-json]][c-shape-json] [![docs.rs][d-shape-json]][r-shape-json] | a decision about a JSON value |
| [`alux-shape-jsonschema`](crates/alux-shape-jsonschema) | [![crates.io][v-shape-jsonschema]][c-shape-jsonschema] [![docs.rs][d-shape-jsonschema]][r-shape-jsonschema] | a JSON Schema document |
| [`alux-shape-text`](crates/alux-shape-text) | [![crates.io][v-shape-text]][c-shape-text] [![docs.rs][d-shape-text]][r-shape-text] | a readable description |
| [`alux-shape-term`](crates/alux-shape-term) | [![crates.io][v-shape-term]][c-shape-term] [![docs.rs][d-shape-term]][r-shape-term] | the term itself |
| [`alux-shape-morph`](crates/alux-shape-morph) | [![crates.io][v-shape-morph]][c-shape-morph] [![docs.rs][d-shape-morph]][r-shape-morph] | another shape |
| [`alux-shape-syn`](crates/alux-shape-syn) | [![crates.io][v-shape-syn]][c-shape-syn] [![docs.rs][d-shape-syn]][r-shape-syn] | built from a serde layout's syntax, not interpreted |

### Of a benchmark

| Crate | | Measures a stated bench with |
| --- | --- | --- |
| [`alux-bench-criterion`](crates/alux-bench-criterion) | [![crates.io][v-bench-criterion]][c-bench-criterion] [![docs.rs][d-bench-criterion]][r-bench-criterion] | [criterion](https://docs.rs/criterion) groups and functions |
| [`alux-bench-direct`](crates/alux-bench-direct) | [![crates.io][v-bench-direct]][c-bench-direct] [![docs.rs][d-bench-direct]][r-bench-direct] | its own runner, saying each case as it finishes |

### Of a law suite

| Crate | | Interprets a suite as |
| --- | --- | --- |
| [`alux-laws-check`](crates/alux-laws-check) | [![crates.io][v-laws-check]][c-laws-check] [![docs.rs][d-laws-check]][r-laws-check] | checks on subjects and inputs, with one report |

### Of Rust source

| Crate | | Interprets or builds a source term as |
| --- | --- | --- |
| [`alux-source-syn`](crates/alux-source-syn) | [![crates.io][v-source-syn]][c-source-syn] [![docs.rs][d-source-syn]][r-source-syn] | a reading of Rust source with [syn](https://docs.rs/syn), syntax only |
| [`alux-source-index`](crates/alux-source-index) | [![crates.io][v-source-index]][c-source-index] [![docs.rs][d-source-index]][r-source-index] | plain values that answer questions |

### Of a web specification

| Crate | | Interprets its specification as |
| --- | --- | --- |
| [`aluxweb-encoding-plain`](crates/aluxweb-encoding-plain) | [![crates.io][v-encoding-plain]][c-encoding-plain] [![docs.rs][d-encoding-plain]][r-encoding-plain] | encodings by their alphabets alone |
| [`aluxweb-origin-memory`](crates/aluxweb-origin-memory) | [![crates.io][v-origin-memory]][c-origin-memory] [![docs.rs][d-origin-memory]][r-origin-memory] | origins in memory |
| [`aluxweb-ws-bytes`](crates/aluxweb-ws-bytes) | [![crates.io][v-ws-bytes]][c-ws-bytes] [![docs.rs][d-ws-bytes]][r-ws-bytes] | RFC 6455 frames and sessions<br>over bytes |
| [`aluxweb-push-webpush`](crates/aluxweb-push-webpush) | [![crates.io][v-push-webpush]][c-push-webpush] [![docs.rs][d-push-webpush]][r-push-webpush] | pushes sent over Web Push<br>with RustCrypto and ureq |
| [`aluxweb-httpcall-rust`](crates/aluxweb-httpcall-rust) | [![crates.io][v-httpcall-rust]][c-httpcall-rust] [![docs.rs][d-httpcall-rust]][r-httpcall-rust] | Rust calls to `alux-http` programs |
| [`aluxweb-httpcall-serde`](crates/aluxweb-httpcall-serde) | [![crates.io][v-httpcall-serde]][c-httpcall-serde] [![docs.rs][d-httpcall-serde]][r-httpcall-serde] | replies read as JSON with serde |
| [`aluxweb-ratelimit-memory`](crates/aluxweb-ratelimit-memory) | [![crates.io][v-ratelimit-memory]][c-ratelimit-memory] [![docs.rs][d-ratelimit-memory]][r-ratelimit-memory] | a token bucket per key, in memory |
| [`aluxweb-acme-sim`](crates/aluxweb-acme-sim) | [![crates.io][v-acme-sim]][c-acme-sim] [![docs.rs][d-acme-sim]][r-acme-sim] | issuance as plain values |
| [`aluxweb-acme-ca`](crates/aluxweb-acme-ca) | [![crates.io][v-acme-ca]][c-acme-ca] [![docs.rs][d-acme-ca]][r-acme-ca] | a certificate authority<br>over P-256 keys |
| [`aluxweb-acme-http`](crates/aluxweb-acme-http) | [![crates.io][v-acme-http]][c-acme-http] [![docs.rs][d-acme-http]][r-acme-http] | ACME over HTTP: a served<br>authority and a client |
| [`aluxweb-acme-server`](crates/aluxweb-acme-server) | [![crates.io][v-acme-server]][c-acme-server] [![docs.rs][d-acme-server]][r-acme-server] | a certificate authority server<br>with real HTTP-01 checks |

### Of a database specification

| Crate | | Interprets its specification as |
| --- | --- | --- |
| [`aluxdb-schema-ruby`](crates/aluxdb-schema-ruby) | [![crates.io][v-schema-ruby]][c-schema-ruby] [![docs.rs][d-schema-ruby]][r-schema-ruby] | a Rails `schema.rb` |
| [`aluxdb-schema-sqlite`](crates/aluxdb-schema-sqlite) | [![crates.io][v-schema-sqlite]][c-schema-sqlite] [![docs.rs][d-schema-sqlite]][r-schema-sqlite] | SQLite statements |
| [`aluxdb-query-value`](crates/aluxdb-query-value) | [![crates.io][v-query-value]][c-query-value] [![docs.rs][d-query-value]][r-query-value] | plain values |
| [`aluxdb-query-memory`](crates/aluxdb-query-memory) | [![crates.io][v-query-memory]][c-query-memory] [![docs.rs][d-query-memory]][r-query-memory] | tables in memory |
| [`aluxdb-query-sqlite`](crates/aluxdb-query-sqlite) | [![crates.io][v-query-sqlite]][c-query-sqlite] [![docs.rs][d-query-sqlite]][r-query-sqlite] | SQLite statements |
| [`aluxdb-migration-memory`](crates/aluxdb-migration-memory) | [![crates.io][v-migration-memory]][c-migration-memory] [![docs.rs][d-migration-memory]][r-migration-memory] | a reference migrator in memory |
| [`aluxdb-migration-sqlite`](crates/aluxdb-migration-sqlite) | [![crates.io][v-migration-sqlite]][c-migration-sqlite] [![docs.rs][d-migration-sqlite]][r-migration-sqlite] | migrations of a SQLite database |

### Other interpretations

| Crate | | Interprets a value as |
| --- | --- | --- |
| [`alux-tokio`](crates/alux-tokio) | [![crates.io][v-tokio]][c-tokio] [![docs.rs][d-tokio]][r-tokio] | bounded [Tokio](https://docs.rs/tokio) channels |

## Semantic shape

```text
published domain spec
    -> tiny capability traits and derived extensions
    -> first-order operations
    -> portable HTTP / JSON-RPC programs
    -> separately published interpreter crate
```

Domain specifications depend on `alux-ext` and whichever transport program crates they expose.
Applications add the interpreter crates they run and configure them.

## Documentation

The [ALUX programming guidelines](https://alux-network.github.io/alux-programming/) teach the method
this workspace follows: designing programs by meaning first, in the style of Conal Elliott's
Denotational Design, with a concrete path into Rust. Read them for the reasoning behind the rules
below.

- [`DENOTATIONAL_DESIGN.md`](DENOTATIONAL_DESIGN.md) defines the meaning-first methodology and review rules.
- [`ARCHITECTURE.md`](ARCHITECTURE.md) maps those rules to the operation and transport-program algebras.
- [`AGENTS.md`](AGENTS.md) is the compact engineering authority and CI checklist.
- [`CONTRIBUTING.md`](CONTRIBUTING.md) describes contribution expectations.

## Development

```sh
just ci
```

That runs, in order, `just fmt`, `just build`, `just clippy`, `just doc`, `just test`, and
`just package`. Each is also runnable on its own during development. The [`justfile`](justfile) holds
the full command every recipe stands for.

## Publication

Packages are licensed under MIT. `just release <crate>:<level>...` bumps, publishes in dependency order, tags, and pushes them in one `chore: release` commit; without `--execute` it is a dry run.

[ga-badge]: https://github.com/alux-network/alux-rust/actions/workflows/rust.yml/badge.svg?branch=master
[ga-url]: https://github.com/alux-network/alux-rust/actions?query=branch:master

[v-http]: https://img.shields.io/crates/v/alux-http
[c-http]: https://crates.io/crates/alux-http
[d-http]: https://docs.rs/alux-http/badge.svg
[r-http]: https://docs.rs/alux-http
[v-rpc]: https://img.shields.io/crates/v/alux-jsonrpc
[c-rpc]: https://crates.io/crates/alux-jsonrpc
[d-rpc]: https://docs.rs/alux-jsonrpc/badge.svg
[r-rpc]: https://docs.rs/alux-jsonrpc
[v-ext]: https://img.shields.io/crates/v/alux-ext
[c-ext]: https://crates.io/crates/alux-ext
[d-ext]: https://docs.rs/alux-ext/badge.svg
[r-ext]: https://docs.rs/alux-ext
[v-macros]: https://img.shields.io/crates/v/alux-ext-macros
[c-macros]: https://crates.io/crates/alux-ext-macros
[d-macros]: https://docs.rs/alux-ext-macros/badge.svg
[r-macros]: https://docs.rs/alux-ext-macros
[v-sdk]: https://img.shields.io/crates/v/alux-sdk
[c-sdk]: https://crates.io/crates/alux-sdk
[d-sdk]: https://docs.rs/alux-sdk/badge.svg
[r-sdk]: https://docs.rs/alux-sdk

[v-sdk-macros]: https://img.shields.io/crates/v/alux-sdk-macros
[c-sdk-macros]: https://crates.io/crates/alux-sdk-macros
[d-sdk-macros]: https://docs.rs/alux-sdk-macros/badge.svg
[r-sdk-macros]: https://docs.rs/alux-sdk-macros

[v-trav]: https://img.shields.io/crates/v/alux-traversable
[c-trav]: https://crates.io/crates/alux-traversable
[d-trav]: https://docs.rs/alux-traversable/badge.svg
[r-trav]: https://docs.rs/alux-traversable

[v-tokio]: https://img.shields.io/crates/v/alux-tokio
[c-tokio]: https://crates.io/crates/alux-tokio
[d-tokio]: https://docs.rs/alux-tokio/badge.svg
[r-tokio]: https://docs.rs/alux-tokio

[v-shape]: https://img.shields.io/crates/v/alux-shape
[c-shape]: https://crates.io/crates/alux-shape
[d-shape]: https://docs.rs/alux-shape/badge.svg
[r-shape]: https://docs.rs/alux-shape

[v-shape-macros]: https://img.shields.io/crates/v/alux-shape-macros
[c-shape-macros]: https://crates.io/crates/alux-shape-macros
[d-shape-macros]: https://docs.rs/alux-shape-macros/badge.svg
[r-shape-macros]: https://docs.rs/alux-shape-macros

[v-shape-text]: https://img.shields.io/crates/v/alux-shape-text
[c-shape-text]: https://crates.io/crates/alux-shape-text
[d-shape-text]: https://docs.rs/alux-shape-text/badge.svg
[r-shape-text]: https://docs.rs/alux-shape-text

[v-shape-json]: https://img.shields.io/crates/v/alux-shape-json
[c-shape-json]: https://crates.io/crates/alux-shape-json
[d-shape-json]: https://docs.rs/alux-shape-json/badge.svg
[r-shape-json]: https://docs.rs/alux-shape-json

[v-shape-rust]: https://img.shields.io/crates/v/alux-shape-rust
[c-shape-rust]: https://crates.io/crates/alux-shape-rust
[d-shape-rust]: https://docs.rs/alux-shape-rust/badge.svg
[r-shape-rust]: https://docs.rs/alux-shape-rust

[v-shape-ts]: https://img.shields.io/crates/v/alux-shape-typescript
[c-shape-ts]: https://crates.io/crates/alux-shape-typescript
[d-shape-ts]: https://docs.rs/alux-shape-typescript/badge.svg
[r-shape-ts]: https://docs.rs/alux-shape-typescript

[v-shape-term]: https://img.shields.io/crates/v/alux-shape-term
[c-shape-term]: https://crates.io/crates/alux-shape-term
[d-shape-term]: https://docs.rs/alux-shape-term/badge.svg
[r-shape-term]: https://docs.rs/alux-shape-term

[v-shape-morph]: https://img.shields.io/crates/v/alux-shape-morph
[c-shape-morph]: https://crates.io/crates/alux-shape-morph
[d-shape-morph]: https://docs.rs/alux-shape-morph/badge.svg
[r-shape-morph]: https://docs.rs/alux-shape-morph

[v-rpc-ts]: https://img.shields.io/crates/v/alux-jsonrpc-typescript
[c-rpc-ts]: https://crates.io/crates/alux-jsonrpc-typescript
[d-rpc-ts]: https://docs.rs/alux-jsonrpc-typescript/badge.svg
[r-rpc-ts]: https://docs.rs/alux-jsonrpc-typescript

[v-text]: https://img.shields.io/crates/v/alux-http-text
[c-text]: https://crates.io/crates/alux-http-text
[d-text]: https://docs.rs/alux-http-text/badge.svg
[r-text]: https://docs.rs/alux-http-text
[v-poem]: https://img.shields.io/crates/v/alux-http-poem
[c-poem]: https://crates.io/crates/alux-http-poem
[d-poem]: https://docs.rs/alux-http-poem/badge.svg
[r-poem]: https://docs.rs/alux-http-poem
[v-actix]: https://img.shields.io/crates/v/alux-http-actix
[c-actix]: https://crates.io/crates/alux-http-actix
[d-actix]: https://docs.rs/alux-http-actix/badge.svg
[r-actix]: https://docs.rs/alux-http-actix
[v-axum]: https://img.shields.io/crates/v/alux-http-axum
[c-axum]: https://crates.io/crates/alux-http-axum
[d-axum]: https://docs.rs/alux-http-axum/badge.svg
[r-axum]: https://docs.rs/alux-http-axum
[v-conformance]: https://img.shields.io/crates/v/alux-http-conformance
[c-conformance]: https://crates.io/crates/alux-http-conformance
[d-conformance]: https://docs.rs/alux-http-conformance/badge.svg
[r-conformance]: https://docs.rs/alux-http-conformance
[v-http-direct]: https://img.shields.io/crates/v/alux-http-direct
[c-http-direct]: https://crates.io/crates/alux-http-direct
[d-http-direct]: https://docs.rs/alux-http-direct/badge.svg
[r-http-direct]: https://docs.rs/alux-http-direct
[v-hyper]: https://img.shields.io/crates/v/alux-http-hyper
[c-hyper]: https://crates.io/crates/alux-http-hyper
[d-hyper]: https://docs.rs/alux-http-hyper/badge.svg
[r-hyper]: https://docs.rs/alux-http-hyper
[v-openapi]: https://img.shields.io/crates/v/alux-http-openapi
[c-openapi]: https://crates.io/crates/alux-http-openapi
[d-openapi]: https://docs.rs/alux-http-openapi/badge.svg
[r-openapi]: https://docs.rs/alux-http-openapi
[v-laws]: https://img.shields.io/crates/v/alux-laws
[c-laws]: https://crates.io/crates/alux-laws
[d-laws]: https://docs.rs/alux-laws/badge.svg
[r-laws]: https://docs.rs/alux-laws
[v-laws-check]: https://img.shields.io/crates/v/alux-laws-check
[c-laws-check]: https://crates.io/crates/alux-laws-check
[d-laws-check]: https://docs.rs/alux-laws-check/badge.svg
[r-laws-check]: https://docs.rs/alux-laws-check
[v-source]: https://img.shields.io/crates/v/alux-source
[c-source]: https://crates.io/crates/alux-source
[d-source]: https://docs.rs/alux-source/badge.svg
[r-source]: https://docs.rs/alux-source
[v-shape-syn]: https://img.shields.io/crates/v/alux-shape-syn
[c-shape-syn]: https://crates.io/crates/alux-shape-syn
[d-shape-syn]: https://docs.rs/alux-shape-syn/badge.svg
[r-shape-syn]: https://docs.rs/alux-shape-syn
[v-source-syn]: https://img.shields.io/crates/v/alux-source-syn
[c-source-syn]: https://crates.io/crates/alux-source-syn
[d-source-syn]: https://docs.rs/alux-source-syn/badge.svg
[r-source-syn]: https://docs.rs/alux-source-syn
[v-source-index]: https://img.shields.io/crates/v/alux-source-index
[c-source-index]: https://crates.io/crates/alux-source-index
[d-source-index]: https://docs.rs/alux-source-index/badge.svg
[r-source-index]: https://docs.rs/alux-source-index
[v-bench]: https://img.shields.io/crates/v/alux-bench
[c-bench]: https://crates.io/crates/alux-bench
[d-bench]: https://docs.rs/alux-bench/badge.svg
[r-bench]: https://docs.rs/alux-bench
[v-bench-direct]: https://img.shields.io/crates/v/alux-bench-direct
[c-bench-direct]: https://crates.io/crates/alux-bench-direct
[d-bench-direct]: https://docs.rs/alux-bench-direct/badge.svg
[r-bench-direct]: https://docs.rs/alux-bench-direct
[v-bench-criterion]: https://img.shields.io/crates/v/alux-bench-criterion
[c-bench-criterion]: https://crates.io/crates/alux-bench-criterion
[d-bench-criterion]: https://docs.rs/alux-bench-criterion/badge.svg
[r-bench-criterion]: https://docs.rs/alux-bench-criterion
[v-parts]: https://img.shields.io/crates/v/alux-http-parts
[c-parts]: https://crates.io/crates/alux-http-parts
[d-parts]: https://docs.rs/alux-http-parts/badge.svg
[r-parts]: https://docs.rs/alux-http-parts
[v-rocket]: https://img.shields.io/crates/v/alux-http-rocket
[c-rocket]: https://crates.io/crates/alux-http-rocket
[d-rocket]: https://docs.rs/alux-http-rocket/badge.svg
[r-rocket]: https://docs.rs/alux-http-rocket
[v-salvo]: https://img.shields.io/crates/v/alux-http-salvo
[c-salvo]: https://crates.io/crates/alux-http-salvo
[d-salvo]: https://docs.rs/alux-http-salvo/badge.svg
[r-salvo]: https://docs.rs/alux-http-salvo
[v-http-ts]: https://img.shields.io/crates/v/alux-http-typescript
[c-http-ts]: https://crates.io/crates/alux-http-typescript
[d-http-ts]: https://docs.rs/alux-http-typescript/badge.svg
[r-http-ts]: https://docs.rs/alux-http-typescript
[v-warp]: https://img.shields.io/crates/v/alux-http-warp
[c-warp]: https://crates.io/crates/alux-http-warp
[d-warp]: https://docs.rs/alux-http-warp/badge.svg
[r-warp]: https://docs.rs/alux-http-warp
[v-rpc-direct]: https://img.shields.io/crates/v/alux-jsonrpc-direct
[c-rpc-direct]: https://crates.io/crates/alux-jsonrpc-direct
[d-rpc-direct]: https://docs.rs/alux-jsonrpc-direct/badge.svg
[r-rpc-direct]: https://docs.rs/alux-jsonrpc-direct
[v-cli]: https://img.shields.io/crates/v/alux-cli
[c-cli]: https://crates.io/crates/alux-cli
[d-cli]: https://docs.rs/alux-cli/badge.svg
[r-cli]: https://docs.rs/alux-cli
[v-cli-direct]: https://img.shields.io/crates/v/alux-cli-direct
[c-cli-direct]: https://crates.io/crates/alux-cli-direct
[d-cli-direct]: https://docs.rs/alux-cli-direct/badge.svg
[r-cli-direct]: https://docs.rs/alux-cli-direct
[v-cli-clap]: https://img.shields.io/crates/v/alux-cli-clap
[c-cli-clap]: https://crates.io/crates/alux-cli-clap
[d-cli-clap]: https://docs.rs/alux-cli-clap/badge.svg
[r-cli-clap]: https://docs.rs/alux-cli-clap
[v-cli-multicall]: https://img.shields.io/crates/v/alux-cli-multicall
[c-cli-multicall]: https://crates.io/crates/alux-cli-multicall
[d-cli-multicall]: https://docs.rs/alux-cli-multicall/badge.svg
[r-cli-multicall]: https://docs.rs/alux-cli-multicall
[v-shape-jsonschema]: https://img.shields.io/crates/v/alux-shape-jsonschema
[c-shape-jsonschema]: https://crates.io/crates/alux-shape-jsonschema
[d-shape-jsonschema]: https://docs.rs/alux-shape-jsonschema/badge.svg
[r-shape-jsonschema]: https://docs.rs/alux-shape-jsonschema
[v-direct]: https://img.shields.io/crates/v/alux-jsonrpc-direct
[c-direct]: https://crates.io/crates/alux-jsonrpc-direct
[d-direct]: https://docs.rs/alux-jsonrpc-direct/badge.svg
[r-direct]: https://docs.rs/alux-jsonrpc-direct

[v-rpsee]: https://img.shields.io/crates/v/alux-jsonrpc-jsonrpsee
[c-rpsee]: https://crates.io/crates/alux-jsonrpc-jsonrpsee
[d-rpsee]: https://docs.rs/alux-jsonrpc-jsonrpsee/badge.svg
[r-rpsee]: https://docs.rs/alux-jsonrpc-jsonrpsee
[v-encoding]: https://img.shields.io/crates/v/aluxweb-encoding
[c-encoding]: https://crates.io/crates/aluxweb-encoding
[d-encoding]: https://docs.rs/aluxweb-encoding/badge.svg
[r-encoding]: https://docs.rs/aluxweb-encoding
[v-origin]: https://img.shields.io/crates/v/aluxweb-origin
[c-origin]: https://crates.io/crates/aluxweb-origin
[d-origin]: https://docs.rs/aluxweb-origin/badge.svg
[r-origin]: https://docs.rs/aluxweb-origin
[v-ws]: https://img.shields.io/crates/v/aluxweb-ws
[c-ws]: https://crates.io/crates/aluxweb-ws
[d-ws]: https://docs.rs/aluxweb-ws/badge.svg
[r-ws]: https://docs.rs/aluxweb-ws
[v-webpush]: https://img.shields.io/crates/v/aluxweb-webpush
[c-webpush]: https://crates.io/crates/aluxweb-webpush
[d-webpush]: https://docs.rs/aluxweb-webpush/badge.svg
[r-webpush]: https://docs.rs/aluxweb-webpush
[v-push]: https://img.shields.io/crates/v/aluxweb-push
[c-push]: https://crates.io/crates/aluxweb-push
[d-push]: https://docs.rs/aluxweb-push/badge.svg
[r-push]: https://docs.rs/aluxweb-push
[v-httpcall]: https://img.shields.io/crates/v/aluxweb-httpcall
[c-httpcall]: https://crates.io/crates/aluxweb-httpcall
[d-httpcall]: https://docs.rs/aluxweb-httpcall/badge.svg
[r-httpcall]: https://docs.rs/aluxweb-httpcall
[v-schema]: https://img.shields.io/crates/v/aluxdb-schema
[c-schema]: https://crates.io/crates/aluxdb-schema
[d-schema]: https://docs.rs/aluxdb-schema/badge.svg
[r-schema]: https://docs.rs/aluxdb-schema
[v-query]: https://img.shields.io/crates/v/aluxdb-query
[c-query]: https://crates.io/crates/aluxdb-query
[d-query]: https://docs.rs/aluxdb-query/badge.svg
[r-query]: https://docs.rs/aluxdb-query
[v-migration]: https://img.shields.io/crates/v/aluxdb-migration
[c-migration]: https://crates.io/crates/aluxdb-migration
[d-migration]: https://docs.rs/aluxdb-migration/badge.svg
[r-migration]: https://docs.rs/aluxdb-migration
[v-auth]: https://img.shields.io/crates/v/aluxweb-auth
[c-auth]: https://crates.io/crates/aluxweb-auth
[d-auth]: https://docs.rs/aluxweb-auth/badge.svg
[r-auth]: https://docs.rs/aluxweb-auth
[v-proxy]: https://img.shields.io/crates/v/aluxweb-proxy
[c-proxy]: https://crates.io/crates/aluxweb-proxy
[d-proxy]: https://docs.rs/aluxweb-proxy/badge.svg
[r-proxy]: https://docs.rs/aluxweb-proxy
[v-webroot]: https://img.shields.io/crates/v/aluxweb-webroot
[c-webroot]: https://crates.io/crates/aluxweb-webroot
[d-webroot]: https://docs.rs/aluxweb-webroot/badge.svg
[r-webroot]: https://docs.rs/aluxweb-webroot
[v-encoding-plain]: https://img.shields.io/crates/v/aluxweb-encoding-plain
[c-encoding-plain]: https://crates.io/crates/aluxweb-encoding-plain
[d-encoding-plain]: https://docs.rs/aluxweb-encoding-plain/badge.svg
[r-encoding-plain]: https://docs.rs/aluxweb-encoding-plain
[v-origin-memory]: https://img.shields.io/crates/v/aluxweb-origin-memory
[c-origin-memory]: https://crates.io/crates/aluxweb-origin-memory
[d-origin-memory]: https://docs.rs/aluxweb-origin-memory/badge.svg
[r-origin-memory]: https://docs.rs/aluxweb-origin-memory
[v-ws-bytes]: https://img.shields.io/crates/v/aluxweb-ws-bytes
[c-ws-bytes]: https://crates.io/crates/aluxweb-ws-bytes
[d-ws-bytes]: https://docs.rs/aluxweb-ws-bytes/badge.svg
[r-ws-bytes]: https://docs.rs/aluxweb-ws-bytes
[v-ratelimit]: https://img.shields.io/crates/v/aluxweb-ratelimit
[c-ratelimit]: https://crates.io/crates/aluxweb-ratelimit
[d-ratelimit]: https://docs.rs/aluxweb-ratelimit/badge.svg
[r-ratelimit]: https://docs.rs/aluxweb-ratelimit
[v-acme]: https://img.shields.io/crates/v/aluxweb-acme
[c-acme]: https://crates.io/crates/aluxweb-acme
[d-acme]: https://docs.rs/aluxweb-acme/badge.svg
[r-acme]: https://docs.rs/aluxweb-acme
[v-ratelimit-memory]: https://img.shields.io/crates/v/aluxweb-ratelimit-memory
[c-ratelimit-memory]: https://crates.io/crates/aluxweb-ratelimit-memory
[d-ratelimit-memory]: https://docs.rs/aluxweb-ratelimit-memory/badge.svg
[r-ratelimit-memory]: https://docs.rs/aluxweb-ratelimit-memory
[v-acme-sim]: https://img.shields.io/crates/v/aluxweb-acme-sim
[c-acme-sim]: https://crates.io/crates/aluxweb-acme-sim
[d-acme-sim]: https://docs.rs/aluxweb-acme-sim/badge.svg
[r-acme-sim]: https://docs.rs/aluxweb-acme-sim
[v-acme-ca]: https://img.shields.io/crates/v/aluxweb-acme-ca
[c-acme-ca]: https://crates.io/crates/aluxweb-acme-ca
[d-acme-ca]: https://docs.rs/aluxweb-acme-ca/badge.svg
[r-acme-ca]: https://docs.rs/aluxweb-acme-ca
[v-acme-http]: https://img.shields.io/crates/v/aluxweb-acme-http
[c-acme-http]: https://crates.io/crates/aluxweb-acme-http
[d-acme-http]: https://docs.rs/aluxweb-acme-http/badge.svg
[r-acme-http]: https://docs.rs/aluxweb-acme-http
[v-acme-server]: https://img.shields.io/crates/v/aluxweb-acme-server
[c-acme-server]: https://crates.io/crates/aluxweb-acme-server
[d-acme-server]: https://docs.rs/aluxweb-acme-server/badge.svg
[r-acme-server]: https://docs.rs/aluxweb-acme-server
[v-push-webpush]: https://img.shields.io/crates/v/aluxweb-push-webpush
[c-push-webpush]: https://crates.io/crates/aluxweb-push-webpush
[d-push-webpush]: https://docs.rs/aluxweb-push-webpush/badge.svg
[r-push-webpush]: https://docs.rs/aluxweb-push-webpush
[v-httpcall-rust]: https://img.shields.io/crates/v/aluxweb-httpcall-rust
[c-httpcall-rust]: https://crates.io/crates/aluxweb-httpcall-rust
[d-httpcall-rust]: https://docs.rs/aluxweb-httpcall-rust/badge.svg
[r-httpcall-rust]: https://docs.rs/aluxweb-httpcall-rust
[v-httpcall-serde]: https://img.shields.io/crates/v/aluxweb-httpcall-serde
[c-httpcall-serde]: https://crates.io/crates/aluxweb-httpcall-serde
[d-httpcall-serde]: https://docs.rs/aluxweb-httpcall-serde/badge.svg
[r-httpcall-serde]: https://docs.rs/aluxweb-httpcall-serde
[v-schema-ruby]: https://img.shields.io/crates/v/aluxdb-schema-ruby
[c-schema-ruby]: https://crates.io/crates/aluxdb-schema-ruby
[d-schema-ruby]: https://docs.rs/aluxdb-schema-ruby/badge.svg
[r-schema-ruby]: https://docs.rs/aluxdb-schema-ruby
[v-schema-sqlite]: https://img.shields.io/crates/v/aluxdb-schema-sqlite
[c-schema-sqlite]: https://crates.io/crates/aluxdb-schema-sqlite
[d-schema-sqlite]: https://docs.rs/aluxdb-schema-sqlite/badge.svg
[r-schema-sqlite]: https://docs.rs/aluxdb-schema-sqlite
[v-query-value]: https://img.shields.io/crates/v/aluxdb-query-value
[c-query-value]: https://crates.io/crates/aluxdb-query-value
[d-query-value]: https://docs.rs/aluxdb-query-value/badge.svg
[r-query-value]: https://docs.rs/aluxdb-query-value
[v-query-memory]: https://img.shields.io/crates/v/aluxdb-query-memory
[c-query-memory]: https://crates.io/crates/aluxdb-query-memory
[d-query-memory]: https://docs.rs/aluxdb-query-memory/badge.svg
[r-query-memory]: https://docs.rs/aluxdb-query-memory
[v-query-sqlite]: https://img.shields.io/crates/v/aluxdb-query-sqlite
[c-query-sqlite]: https://crates.io/crates/aluxdb-query-sqlite
[d-query-sqlite]: https://docs.rs/aluxdb-query-sqlite/badge.svg
[r-query-sqlite]: https://docs.rs/aluxdb-query-sqlite
[v-migration-memory]: https://img.shields.io/crates/v/aluxdb-migration-memory
[c-migration-memory]: https://crates.io/crates/aluxdb-migration-memory
[d-migration-memory]: https://docs.rs/aluxdb-migration-memory/badge.svg
[r-migration-memory]: https://docs.rs/aluxdb-migration-memory
[v-migration-sqlite]: https://img.shields.io/crates/v/aluxdb-migration-sqlite
[c-migration-sqlite]: https://crates.io/crates/aluxdb-migration-sqlite
[d-migration-sqlite]: https://docs.rs/aluxdb-migration-sqlite/badge.svg
[r-migration-sqlite]: https://docs.rs/aluxdb-migration-sqlite
