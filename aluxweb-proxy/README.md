# aluxweb-proxy

`aluxweb-proxy` specifies a gate in front of a service, independent of transport. For each request the gate decides one [`Passage`]: answer it itself, forward it to the service as an authenticated actor, or reject it. The gate has no authentication or authorization of its own. [`ArrivalAlg`] reads the request's credentials, capability, and resource, and [`aluxweb-auth`](https://docs.rs/aluxweb-auth)'s `AccessExt::access` checks them: authenticate, then authorize. Any implementation of `AuthenticationAlg` and `AuthorizationAlg` can back the gate.

```rust ignore
/// Returns what becomes of the request. Authentication runs before authorization, so a request
/// with no actor is sent to sign in whatever it asks. The part of the gate's own surface for
/// signed-in users needs only authentication, so it is answered even when authorization fails.
fn passage(&self, request: &Request) -> Passage<Actor, Denial>;

/// Answers the request as its passage says.
async fn pass(&self, request: Request) -> Response;
```

[`GateExt::passage`] decides the passage, and [`GateExt::pass`] answers it:

| Passage | When | Answered by |
| --- | --- | --- |
| [`Passage::Unserved`] | The site it reached is served nowhere: before anything else, signing in included, so nobody learns more than that nothing is there | [`AnswerAlg::answer_unserved`] |
| [`Passage::CrossSite`] | Another site's page asks to change something | [`AnswerAlg::answer_cross_site`] |
| [`Passage::Own`] | The gate's own surface, such as signing in; or the part only someone signed in reaches, such as their devices, which asks nothing more of them | [`AnswerAlg::answer_own`] |
| [`Passage::Forward`] | Someone signed in, authorized for what the request asks | [`ForwardAlg::forward`], as them |
| [`Passage::Forbidden`] | Someone signed in, not authorized for it | [`AnswerAlg::answer_forbidden`], with the reason |
| [`Passage::ToSignIn`] | Nobody signed in, and a person is navigating | [`AnswerAlg::answer_to_signin`] |
| [`Passage::Refused`] | Nobody signed in, and a program is calling | [`AnswerAlg::answer_refused`] |

| Algebra | Meaning |
| --- | --- |
| [`ArrivalAlg`] | What the gate reads from a request: whether the gate serves the site it reached, whether it is for its own surface, its credentials, what it asks to do and of what, whether a person is navigating, whether another site's page sent it |
| [`AnswerAlg`] | Answering at the gate: its own surface, sending to sign in, refusing, forbidding |
| [`ForwardAlg`] | Handing a request to the service as the actor; the service learns who is asking from the gate alone |

A term over the gate: whether a request reaches the service.

```rust
use aluxweb_auth::{AuthenticationAlg, AuthorizationAlg};
use alux_ext::ext;
use aluxweb_proxy::{AnswerAlg, ArrivalAlg, ForwardAlg, GateExt as _, Passage};

/// Tells which requests the service sees.
#[ext(name = ReachesExt)]
pub impl<This, Request, Credentials, Capability, Resource, Actor, Denial, Response> This
where
    This: ArrivalAlg<Request = Request, Credentials = Credentials, Capability = Capability, Resource = Resource>
        + AuthenticationAlg<Credentials = Credentials, Actor = Actor>
        + AuthorizationAlg<Actor = Actor, Capability = Capability, Resource = Resource, Denial = Denial>
        + AnswerAlg<Request = Request, Response = Response, Denial = Denial>
        + ForwardAlg<Request = Request, Actor = Actor, Response = Response>,
{
    /// Tells whether the gate forwards the request to the service.
    fn reaches_service(&self, request: &Request) -> bool {
        matches!(self.passage(request), Passage::Forward(_))
    }
}
```

## Who a request acts as

Over HTTP the service learns who a forwarded request acts as from two headers only the gate states: [`USER_ID_HEADER`] (`x-user-id`), the person's stable identity, and [`USER_NAME_HEADER`] (`x-user-name`), their display name as percent-encoded UTF-8. Whatever a caller states there is replaced, and a request that skips the gate states nothing.

| Algebra | Meaning |
| --- | --- |
| [`HeadersAlg`] | Reading, setting, and removing a request's headers |
| [`PassThroughAlg`] | Whether a request's site is chosen to pass through, is the gate's own, arrived over plain HTTP, or comes from a banned address |

| Extension | Meaning |
| --- | --- |
| [`IdentityExt`] | Stating who a request acts as in place of what it stated, forgetting it, and reading it as the service does |
| [`PassThroughExt`] | Whether a request skips the gate: chosen, not the gate's own host, not over plain HTTP, not banned; one that skips forgets any identity it states |

## Pages from other origins

Whether another site's page sent a request ([`ArrivalAlg::arrival_cross_site`]) is derived by [`CrossSiteExt::sent_cross_site`] from what the request says and from the origins its site allows:

| The request | Cross-site |
| --- | --- |
| Reads, such as a page or a file | Never |
| Acts (changes something, or opens a WebSocket or a feed of live changes) with a body only a form sends | Always |
| Acts, sent by no page ([`Sender::Nobody`]) or by the site's own ([`Sender::Itself`]) | Never |
| Acts, sent by another origin's page ([`Sender::Elsewhere`]) | Unless the site allows that exact origin; an origin the browser did not name is never allowed |

A site allows no other origin unless it names them, so a sibling subdomain is refused like any other site. A page from the site's own origin is never cross-site, whatever else the browser says.

Each site also states the origin people reach it at ([`SiteOriginsAlg::site_own_origin`]), such as `https://chat.example`. Where a request arrived is that origin ([`SiteOriginExt::arrival_origin`]), never what its `Host` or `X-Forwarded-Proto` say: whether it is reached over TLS, so whether cookies are `Secure`, the origin passkeys are checked against, and the host sessions belong to all follow from configuration. A `Host` naming no site is served nothing ([`SiteOriginExt::arrival_served_at`]), before anyone signs in.

| Algebra | Meaning |
| --- | --- |
| [`SenderAlg`] | What the decision reads from a request: the site it reached, whether it acts, whether its body is a form's, and which page sent it |
| [`SiteOriginsAlg`] | A site's own origin, and the other origins whose pages it lets act, such as its own application served elsewhere |

## One gate, many sites

The carriers are the interpreter's, so a gate in front of several sites is an interpretation of the same passage:

| Algebra | A gate in front of one service | A gate in front of many sites |
| --- | --- | --- |
| `ArrivalAlg::arrival_served` | Every site | The sites the application keeps |
| `ArrivalAlg::Resource` | Nothing to tell apart | The site the request reached |
| `ArrivalAlg::Capability` | Nothing to tell apart | What the request does, such as reading or changing |
| `AuthorizationAlg` | Anyone signed in | The application's grants: who may use which site, and how |
| `ForwardAlg` | The one service | The service behind the site the request reached, or files from its directory |
| `AuthenticationAlg` | Whoever the session signs in | The same, with sessions bound to the site they were opened at |

How the actor travels is the interpreter's: over HTTP as headers the gate replaces, or in process, handed over directly.

## Relaying datagrams

A gate also relays the datagrams of calls' audio and video, which carry no site: a peer's flow goes along the route its first datagram names, and every later one from that peer follows it until the flow ends. This is [`RelayExt::relay`]:

| Relay | When |
| --- | --- |
| [`Relay::Along`] | The peer's flow already goes along the route, whatever the datagram names itself |
| [`Relay::Opened`] | The peer has no flow, and the datagram names a route the gate keeps: the flow opens along it |
| [`Relay::Dropped`] | The peer has no flow, and the datagram names no route the gate keeps |

| Algebra | Meaning |
| --- | --- |
| [`DatagramAlg`] | Which route a datagram names, such as the application that granted its STUN username |
| [`FlowsAlg`] | Each peer's flow: the route it goes along, opening it, and ending it, as when it falls silent |

Who may join a call is not the gate's: the application grants the ICE username a flow opens with, and gives it with its password only to whoever its HTTP surface, behind the gate, lets in, and checks the password itself.

## Laws

The laws are five programs, checked by [`alux-laws-check`](https://docs.rs/alux-laws-check). Each law takes a request, peer, or datagram of the kind it is about, such as [`Unserved`] or [`Opening`], so a run finds it by type: The laws compile under the `laws` feature, which an interpreter enables in its `[dev-dependencies]`.

- [`gate_laws()`] ([`GateLaws`]): a request is answered as its passage says; a site served nowhere is answered first, then another site's page, then the gate's own surface, its signed-in surface only to someone signed in, and everything else only as someone authorized.
- [`relay_laws()`] ([`RelayLaws`]): a datagram naming a route opens its peer's flow and later ones follow it; nothing else opens one; an ended flow is read afresh; a peer admitted no flow opens none.
- [`identity_laws()`] ([`IdentityLaws`]): the service reads exactly who the gate stated, whatever the request stated before, and a forgotten identity leaves nothing stated.
- [`pass_through_laws()`] ([`PassThroughLaws`]): a request passing through states no identity, and one left for the gate is untouched.
- [`cross_site_laws()`] ([`CrossSiteLaws`]): reading is never cross-site, an acting form always is, acting from another origin is unless it is the site's own or allowed, and a request is answered at its site's configured origin.
