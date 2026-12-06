use alux_ext::ext;
use aluxweb_auth::{AccessDenial, AccessExt, AuthenticationAlg, AuthorizationAlg};
use core::future::Future;

/// Says what becomes of a request at the gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Passage<Actor, Denial> {
    /// It reached a site the gate serves nothing at: it is answered as nothing being there,
    /// before anything else, signing in included.
    Unserved,
    /// It would change something on behalf of a page another site served: it is refused,
    /// whoever it would act as, so no other site signs a person in, out, or acts for them.
    CrossSite,
    /// The gate answers it itself: it is for the gate's own surface, such as signing in.
    Own,
    /// It goes on to the service, acting as the actor.
    Forward(Actor),
    /// Someone is signed in, but may not do what it asks of what it asks for: it is refused for
    /// the reason given, and does not reach the service.
    Forbidden(Denial),
    /// Nobody is signed in, and a person is navigating: they are sent to sign in first.
    ToSignIn,
    /// Nobody is signed in, and nothing is navigating: it is refused.
    Refused,
}

/// Reads what the gate needs from a request.
pub trait ArrivalAlg {
    /// A request as it arrived.
    type Request;
    /// The credentials a request presents.
    type Credentials;
    /// What a request asks to do, such as reading or changing.
    type Capability;
    /// What a request asks it of, such as the site it reached.
    type Resource;

    /// Tells whether the gate serves the site the request reached.
    fn arrival_served(&self, request: &Self::Request) -> bool;

    /// Tells whether the request is for the gate's own surface, answered with nobody signed in.
    fn arrival_own(&self, request: &Self::Request) -> bool;

    /// Tells whether the request is for the gate's own surface that only someone signed in
    /// reaches, such as the devices they signed in on.
    fn arrival_own_signed_in(&self, request: &Self::Request) -> bool;

    /// Returns the credentials the request presents, such as its session cookie and host.
    fn arrival_credentials(&self, request: &Self::Request) -> Self::Credentials;

    /// Returns what the request asks to do.
    fn arrival_capability(&self, request: &Self::Request) -> Self::Capability;

    /// Returns what the request asks it of; a gate in front of several sites names the site the
    /// request reached.
    fn arrival_resource(&self, request: &Self::Request) -> Self::Resource;

    /// Tells whether a person is navigating to a page, rather than a program calling.
    fn arrival_navigates(&self, request: &Self::Request) -> bool;

    /// Tells whether the request would change something on behalf of a page another site served,
    /// as the browser that sent it says, or with a body only such a page's form sends; derived by
    /// [`CrossSiteExt::sent_cross_site`](crate::CrossSiteExt) from the origins each site allows.
    fn arrival_cross_site(&self, request: &Self::Request) -> bool;
}

/// Answers a request at the gate.
pub trait AnswerAlg {
    /// A request as it arrived.
    type Request;
    /// An answer.
    type Response;
    /// Explains why someone signed in may not do what a request asks.
    type Denial;

    /// Answers a request for a site the gate serves nothing at, as nothing being there.
    fn answer_unserved(&self) -> Self::Response;

    /// Answers a request for the gate's own surface.
    fn answer_own(&self, request: Self::Request) -> impl Future<Output = Self::Response>;

    /// Sends a person to sign in, returning afterward to where they were going.
    fn answer_to_signin(&self, request: &Self::Request) -> Self::Response;

    /// Refuses a request nobody signed in made.
    fn answer_refused(&self) -> Self::Response;

    /// Refuses a request someone signed in made but may not, for the reason given.
    fn answer_forbidden(&self, request: &Self::Request, denial: Self::Denial) -> Self::Response;

    /// Refuses a request that would change something on behalf of another site's page.
    fn answer_cross_site(&self) -> Self::Response;
}

/// Hands a request on to the service the gate is in front of.
///
/// The service learns who the request acts as from the gate, and only from it: what the request
/// said about who it was, and the credentials the gate read, do not reach the service. How the
/// actor travels is the interpreter's: over HTTP, stated by
/// [`IdentityExt::identity_state`](crate::IdentityExt) in place of whatever the request stated; in
/// process, handed over directly.
pub trait ForwardAlg {
    /// A request as it arrived.
    type Request;
    /// Identifies who the request acts as.
    type Actor;
    /// An answer.
    type Response;

    /// Forwards the request to the service, acting as the actor, and returns its answer.
    fn forward(&self, request: Self::Request, actor: Self::Actor) -> impl Future<Output = Self::Response>;
}

/// Derives the gate. It checks a request in this order and stops at the first match: a site it does
/// not serve is answered as unserved, a change sent by another site's page is refused, and a request
/// for its own surface is answered there. Every other request goes through `aluxweb-auth`'s access: an
/// authorized actor is forwarded, an unauthorized one is forbidden, and a request with no actor is
/// sent to sign in when a person navigates, or refused otherwise.
#[ext(name = GateExt)]
pub impl<This, Request, Credentials, Capability, Resource, Actor, Denial, Response> This
where
    This: ArrivalAlg<Request = Request, Credentials = Credentials, Capability = Capability, Resource = Resource>
        + AuthenticationAlg<Credentials = Credentials, Actor = Actor>
        + AuthorizationAlg<Actor = Actor, Capability = Capability, Resource = Resource, Denial = Denial>
        + AnswerAlg<Request = Request, Response = Response, Denial = Denial>
        + ForwardAlg<Request = Request, Actor = Actor, Response = Response>,
{
    /// Returns what becomes of the request. Authentication runs before authorization, so a request
    /// with no actor is sent to sign in whatever it asks. The part of the gate's own surface for
    /// signed-in users needs only authentication, so it is answered even when authorization fails.
    fn passage(&self, request: &Request) -> Passage<Actor, Denial> {
        if !self.arrival_served(request) {
            return Passage::Unserved;
        }
        if self.arrival_cross_site(request) {
            return Passage::CrossSite;
        }
        if self.arrival_own(request) {
            return Passage::Own;
        }
        let credentials = self.arrival_credentials(request);
        let asked = (self.arrival_capability(request), self.arrival_resource(request));
        let own = self.arrival_own_signed_in(request);
        match self.access(&credentials, &asked.0, &asked.1) {
            Ok(_) | Err(AccessDenial::Unauthorized(_)) if own => Passage::Own,
            Ok(actor) => Passage::Forward(actor),
            Err(AccessDenial::Unauthorized(denial)) => Passage::Forbidden(denial),
            Err(AccessDenial::Unauthenticated) if self.arrival_navigates(request) => Passage::ToSignIn,
            Err(AccessDenial::Unauthenticated) => Passage::Refused,
        }
    }

    /// Answers the request as its passage says.
    async fn pass(&self, request: Request) -> Response {
        let passage = self.passage(&request);
        self.answer_passage(request, passage).await
    }

    /// Answers the request as the passage says.
    async fn answer_passage(&self, request: Request, passage: Passage<Actor, Denial>) -> Response {
        match passage {
            Passage::Unserved => self.answer_unserved(),
            Passage::Own => self.answer_own(request).await,
            Passage::Forward(actor) => self.forward(request, actor).await,
            Passage::Forbidden(denial) => self.answer_forbidden(&request, denial),
            Passage::ToSignIn => self.answer_to_signin(&request),
            Passage::Refused => self.answer_refused(),
            Passage::CrossSite => self.answer_cross_site(),
        }
    }
}
