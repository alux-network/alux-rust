use crate::{AnswerAlg, ArrivalAlg, ForwardAlg, GateExt, Passage};
use alux_ext::ext;
use alux_laws::laws;
use aluxweb_auth::{AccessExt, AuthenticationAlg, AuthorizationAlg};
use anyhow::{Result, ensure};
use core::fmt::Debug;
use futures::executor::block_on;

/// What the gate must do, over any interpreter of arrivals, access, answers, and
/// forwarding, each over a request the harness builds to meet what the law says of it.
#[ext(name = GateLaws, defunc(via = laws))]
pub impl<This, Request, Credentials, Capability, Resource, Actor, Denial, Response> This
where
    This: ArrivalAlg<Request = Request, Credentials = Credentials, Capability = Capability, Resource = Resource>
        + AuthenticationAlg<Credentials = Credentials, Actor = Actor>
        + AuthorizationAlg<Actor = Actor, Capability = Capability, Resource = Resource, Denial = Denial>
        + AnswerAlg<Request = Request, Response = Response, Denial = Denial>
        + ForwardAlg<Request = Request, Actor = Actor, Response = Response>,
    Actor: PartialEq + Debug,
    Denial: PartialEq + Debug,
    Response: PartialEq + Debug,
{
    /// A request is answered as its passage says, whatever it is: a site served
    /// nowhere as nothing there, its own surface by the gate, an actor's request forwarded as them.
    fn passing_answers_the_passage(&self, Remade(request): &Remade<Request>) -> Result<()> {
        let passage = self.passage(&request());
        let answered = block_on(self.answer_passage(request(), passage));
        ensure!(block_on(self.pass(request())) == answered, "a request was not answered as its passage says");
        Ok(())
    }

    /// A site served nowhere is answered as nothing there before anything else.
    fn a_site_served_nowhere_is_answered_before_anything_else(
        &self,
        Unserved(request): &Unserved<Request>,
    ) -> Result<()> {
        ensure!(!self.arrival_served(request), "the request reached a site served here");
        ensure!(self.passage(request) == Passage::Unserved, "a site served nowhere was answered");
        Ok(())
    }

    /// A request another site's page sent changes nothing, whoever it would act as.
    fn another_sites_page_changes_nothing(&self, FromAnotherSite(request): &FromAnotherSite<Request>) -> Result<()> {
        ensure!(self.arrival_served(request) && self.arrival_cross_site(request), "the request is not cross-site");
        ensure!(self.passage(request) == Passage::CrossSite, "another site's page passed the gate");
        Ok(())
    }

    /// The gate answers its own surface with nobody signed in.
    fn the_gate_answers_its_own_surface_to_anyone(&self, OwnSurface(request): &OwnSurface<Request>) -> Result<()> {
        let credentials = self.arrival_credentials(request);
        ensure!(self.authenticate(&credentials).is_none(), "the request is signed in");
        ensure!(self.arrival_own(request) && !self.arrival_cross_site(request), "the request is not the gate's");
        ensure!(self.passage(request) == Passage::Own, "the gate did not answer its own surface");
        Ok(())
    }

    /// The gate answers its signed-in surface to anyone signed in, whatever they are
    /// authorized for, and sends anyone else to sign in or refuses them.
    fn the_signed_in_surface_is_only_for_someone_signed_in(
        &self,
        SignedInSurface(request): &SignedInSurface<Request>,
    ) -> Result<()> {
        ensure!(self.arrival_own_signed_in(request) && !self.arrival_own(request), "the request is not signed-in");
        let signed_in = self.authenticate(&self.arrival_credentials(request)).is_some();
        let expected = match (signed_in, self.arrival_navigates(request)) {
            (true, _) => Passage::Own,
            (false, true) => Passage::ToSignIn,
            (false, false) => Passage::Refused,
        };
        ensure!(self.passage(request) == expected, "the signed-in surface was not answered as who asks says");
        Ok(())
    }

    /// A request for anything else goes on as whoever access admits, is forbidden
    /// with authorization's denial, or, with nobody signed in, is sent to sign in when a person
    /// navigates and refused otherwise.
    fn a_request_goes_on_only_as_someone_authorized(&self, Onward(request): &Onward<Request>) -> Result<()> {
        ensure!(
            self.arrival_served(request)
                && !self.arrival_cross_site(request)
                && !self.arrival_own(request)
                && !self.arrival_own_signed_in(request),
            "the request is for the gate itself"
        );
        let credentials = self.arrival_credentials(request);
        let (capability, resource) = (self.arrival_capability(request), self.arrival_resource(request));
        let expected = match self.authenticate(&credentials) {
            Some(actor) => match self.authorize(&actor, &capability, &resource) {
                Ok(()) => Passage::Forward(actor),
                Err(denial) => Passage::Forbidden(denial),
            },
            None if self.arrival_navigates(request) => Passage::ToSignIn,
            None => Passage::Refused,
        };
        ensure!(self.passage(request) == expected, "a request passed otherwise than access says");
        if let Ok(actor) = self.access(&credentials, &capability, &resource) {
            ensure!(self.passage(request) == Passage::Forward(actor), "access and the gate disagree");
        }
        Ok(())
    }
}

/// Makes the same request afresh, for a law that both passes and answers it.
#[derive(Clone, Copy, Debug)]
pub struct Remade<Request>(pub fn() -> Request);

/// A request for a site served nowhere.
#[derive(Clone, Debug)]
pub struct Unserved<Request>(pub Request);

/// A request another site's page sent to a site served here.
#[derive(Clone, Debug)]
pub struct FromAnotherSite<Request>(pub Request);

/// A request for the gate's own surface, with nobody signed in.
#[derive(Clone, Debug)]
pub struct OwnSurface<Request>(pub Request);

/// A request for the gate's signed-in surface.
#[derive(Clone, Debug)]
pub struct SignedInSurface<Request>(pub Request);

/// A request for anything but the gate itself, at a site served here, from no other site.
#[derive(Clone, Debug)]
pub struct Onward<Request>(pub Request);
