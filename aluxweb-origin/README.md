# aluxweb-origin

States what a web origin means before anything chooses how to hold one. An origin is a scheme, a host, and a port, as [RFC 6454](https://www.rfc-editor.org/rfc/rfc6454) states it: two pages share an origin exactly when all three are equal. The scheme says whether the origin is reached over TLS and which port it takes when none is named; the host has no letter case; an origin is written as a browser sends it, its port left out when it is the scheme's own.

The crate is a specification. It depends only on [`alux-ext`](https://docs.rs/alux-ext), and, under its `laws` feature, on [`alux-laws`](https://docs.rs/alux-laws) for its laws, and names no transport, server, or HTTP library. Signing in ([`alux-signin`](https://docs.rs/alux-signin)), WebSocket addresses ([`aluxweb-ws`](https://docs.rs/aluxweb-ws)), and the gate ([`aluxweb-proxy`](https://docs.rs/aluxweb-proxy)) read origins through it, so none of them decides alone what an origin is or whether it is secure.

## Primitives

| Algebra | Meaning |
| --- | --- |
| [`SchemeAlg`] | Which schemes there are, by name, and what each means: whether it runs over TLS, the port it takes when none is named, and the scheme that reaches the same origin another way |
| [`OriginAlg`] | Makes an origin of a scheme, a host, and a port, and observes each back |

Both carriers are the interpreter's, and so are the schemes: this crate names the web's, and another interpretation may name more, such as `ftp` at 21 with no pair, or fewer, or compose them differently, and every derived meaning and law holds of it unchanged.

## Derived meaning

[`OriginExt`] derives every reading and writing of an origin from the primitives alone:

| Operation | Meaning |
| --- | --- |
| [`OriginExt::origin_read`] | Reads `scheme://host[:port]`, nothing after it but a `/`, under a scheme the interpretation names; anything else is no origin |
| [`OriginExt::origin_of_url`] | Reads the origin of an absolute URL, whatever path, query, or fragment follows its authority |
| [`OriginExt::origin_at`] | Reads the origin at an authority, `host[:port]`, under a scheme |
| [`OriginExt::origin_at_own_port`] | Whether the origin is at its scheme's own port |
| [`OriginExt::origin_authority`] | The host, with the port only when it is not the scheme's own: what a `Host` header says |
| [`OriginExt::origin_written`] | The origin as a browser sends it in `Origin`: `scheme://authority` |
| [`OriginExt::origin_secure`] | Whether the origin is reached over TLS |
| [`OriginExt::origin_with_scheme`] | The same host under another scheme, at the same named port, or at the new scheme's own |
| [`OriginExt::origin_paired`] | The same host reached the paired way, a WebSocket's for HTTP's; none when its scheme has no pair |
| [`OriginExt::origin_server_name`] | The host as TLS names a server, an IPv6 address without its brackets |

## The web's schemes

| Algebra | Meaning |
| --- | --- |
| [`WebSchemesAlg`] | The web's schemes as terms of the interpreter's carrier: `http`, `https`, `ws`, `wss` |

[`WebSchemeExt`] derives from the four terms whether a scheme is HTTP's or a WebSocket's, and HTTP over TLS or in the clear as asked, so a caller asks of a scheme without knowing how it is held.

## Laws

Laws are methods of [`OriginLaws`] and [`WebSchemesLaws`], over the algebras alone, whose programs [`origin_laws()`] and [`web_schemes_laws()`] are checked by [`alux-laws-check`](https://docs.rs/alux-laws-check). Each states an equivalence or a distinction every interpretation preserves, for whichever scheme, host, port, or origin it is asked about; an interpreter's tests check them on the values it carries. The laws compile under the `laws` feature, which an interpreter enables in its `[dev-dependencies]`.

| Law | Statement |
| --- | --- |
| [`OriginLaws::a_scheme_is_named_by_its_name_in_any_case`] | A scheme is the scheme its name names, and letter case does not distinguish names |
| [`OriginLaws::a_pair_is_as_secure_and_pairs_back`] | A scheme's pair is another scheme, as secure, whose pair it is |
| [`OriginLaws::an_origin_is_its_scheme_host_and_port`] | An origin observes exactly what it was made of, so origins are equal exactly when scheme, host, and port are |
| [`OriginLaws::the_scheme_distinguishes_origins`] | Different schemes make different origins of one host and port |
| [`OriginLaws::the_schemes_own_port_goes_unwritten`] | The authority and the written origin name the port exactly when it is not the scheme's own |
| [`OriginLaws::an_origin_reads_back_from_what_it_writes`] | Reading what an origin writes gives it back, in any letter case, with a trailing `/`, or with the scheme's own port written out |
| [`OriginLaws::only_an_origin_is_read`] | What an origin writes followed by a path, query, or fragment, with credentials, with a port that is no number, or under a scheme nobody named, is no origin |
| [`OriginLaws::another_scheme_keeps_the_host_and_a_named_port`] | Under another scheme an origin keeps its host, and its port unless that was its scheme's own |
| [`WebSchemesLaws::the_web_schemes_are_as_the_web_says`] | The four terms are told apart, named `http`, `https`, `ws`, `wss`, secure at 443 over TLS and in the clear at 80, HTTP paired with WebSocket |

[`aluxweb-origin-memory`](https://docs.rs/aluxweb-origin-memory) interprets the specification in memory, and its tests hold it, and an interpretation that names `ftp` beside the web's schemes, to every law.

## Using it

Another specification consumes origins through its own algebras and these bounds alone. Deciding whether a page may act at a site, given the origin each site is configured with, is an extension over one primitive of its own and [`OriginAlg`]:

```rust
use alux_ext::ext;
use aluxweb_origin::{OriginAlg, OriginExt as _, SchemeAlg};

/// States where each site is reached.
pub trait SitesAlg {
    /// An origin, as the interpreter holds it.
    type Origin;

    /// Returns the origin the site at the host is configured with, if any.
    fn site_origin(&self, host: &str) -> Option<Self::Origin>;
}

/// Derives whether a page acts at the site it reached.
#[ext(name = SameSiteExt)]
pub impl<This, Origin, Scheme> This
where
    This: SitesAlg<Origin = Origin> + OriginAlg<Origin = Origin, Scheme = Scheme> + SchemeAlg<Scheme = Scheme>,
    Origin: PartialEq,
{
    /// Tells whether the origin the page names is the configured origin of the site the request
    /// named.
    fn page_is_the_site(&self, page: &str, host: &str) -> bool {
        self.origin_read(page).is_some_and(|page| self.site_origin(host) == Some(page))
    }

    /// Tells whether the site at the host is reached over TLS, as configured, never as a
    /// request says.
    fn site_is_secure(&self, host: &str) -> bool {
        self.site_origin(host).is_some_and(|site| self.origin_secure(&site))
    }
}
```
