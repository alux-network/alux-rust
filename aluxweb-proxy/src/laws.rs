use crate::{
    AnswerAlg, ArrivalAlg, CrossSiteExt, DatagramAlg, FlowsAlg, ForwardAlg, GateExt, Passage, Relay, RelayExt, Sender,
    SenderAlg, SiteOriginExt, SiteOriginsAlg,
};
use alux_ext::ext;
use alux_laws::laws;
use aluxweb_auth::{AccessExt, AuthenticationAlg, AuthorizationAlg};
use anyhow::{Result, bail, ensure};
use core::fmt::Debug;
use futures::executor::block_on;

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

/// A peer's datagram naming a route, and a later datagram from the peer.
#[derive(Clone, Debug)]
pub struct Opening<Peer, Datagram> {
    /// Who sends.
    pub peer: Peer,
    /// The datagram naming a route.
    pub opening: Datagram,
    /// A later datagram, whatever it names.
    pub later: Datagram,
}

/// A datagram naming no route, from a peer with no flow.
#[derive(Clone, Debug)]
pub struct Unnamed<Peer, Datagram> {
    /// Who sends.
    pub peer: Peer,
    /// The datagram naming nothing.
    pub datagram: Datagram,
}

/// A datagram naming a route, and one naming nothing sent after the flow it opened ended.
#[derive(Clone, Debug)]
pub struct Reopening<Peer, Datagram> {
    /// Who sends.
    pub peer: Peer,
    /// The datagram naming a route.
    pub opening: Datagram,
    /// The datagram naming nothing.
    pub unnamed: Datagram,
}

/// A datagram naming a route, from a peer admitted no flow.
#[derive(Clone, Debug)]
pub struct Unadmitted<Peer, Datagram> {
    /// Who sends.
    pub peer: Peer,
    /// The datagram naming a route.
    pub opening: Datagram,
}

/// A request that only reads.
#[derive(Clone, Debug)]
pub struct Reading<Request>(pub Request);

/// A request whose form body acts.
#[derive(Clone, Debug)]
pub struct ActingForm<Request>(pub Request);

/// A request that acts.
#[derive(Clone, Debug)]
pub struct Acting<Request>(pub Request);

/// A request at any site.
#[derive(Clone, Debug)]
pub struct AtSite<Request>(pub Request);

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

/// What relaying datagrams must do, over any interpreter of routes and flows.
#[ext(name = RelayLaws, defunc(via = laws))]
pub impl<This, Peer, Datagram, Route> This
where
    This: DatagramAlg<Datagram = Datagram, Route = Route> + FlowsAlg<Peer = Peer, Route = Route>,
    Route: Clone + PartialEq + Debug,
{
    /// A datagram naming a route opens its peer's flow there, and that every later
    /// datagram follows that flow, whatever it names.
    fn a_datagram_naming_a_route_opens_its_flow_and_later_ones_follow(
        &mut self,
        Opening { peer, opening, later }: &Opening<Peer, Datagram>,
    ) -> Result<()> {
        ensure!(self.flow_route(peer).is_none() && self.flow_admits(peer), "the peer cannot open a flow");
        let Some(route) = self.datagram_route(opening) else { bail!("the opening datagram names no route") };
        ensure!(self.relay(peer, opening) == Relay::Opened(route.clone()), "a named route did not open");
        ensure!(self.relay(peer, later) == Relay::Along(route.clone()), "a later datagram did not follow its flow");
        ensure!(self.relay(peer, opening) == Relay::Along(route.clone()), "a later datagram moved its flow");
        ensure!(self.flow_route(peer) == Some(route), "the flow was not kept");
        Ok(())
    }

    /// A datagram from a peer with no flow naming no route is dropped, opening nothing.
    fn a_datagram_from_nowhere_naming_nothing_is_dropped(
        &mut self,
        Unnamed { peer, datagram }: &Unnamed<Peer, Datagram>,
    ) -> Result<()> {
        ensure!(self.flow_route(peer).is_none(), "the peer has a flow");
        ensure!(self.datagram_route(datagram).is_none(), "the datagram names a route");
        ensure!(self.relay(peer, datagram) == Relay::Dropped, "a datagram naming nothing was relayed");
        ensure!(self.flow_route(peer).is_none(), "a dropped datagram opened a flow");
        Ok(())
    }

    /// An ended flow is read afresh from the next datagram.
    fn an_ended_flow_is_read_afresh(
        &mut self,
        Reopening { peer, opening, unnamed }: &Reopening<Peer, Datagram>,
    ) -> Result<()> {
        self.relay(peer, opening);
        self.flow_end(peer);
        ensure!(self.flow_route(peer).is_none(), "an ended flow stayed");
        ensure!(self.relay(peer, unnamed) == Relay::Dropped, "an ended flow still relayed");
        let Some(route) = self.datagram_route(opening) else { bail!("the opening datagram names no route") };
        ensure!(self.relay(peer, opening) == Relay::Opened(route), "an ended flow did not open again");
        Ok(())
    }

    /// A peer admitted no flow opens none, whatever its datagrams name.
    fn a_peer_admitted_no_flow_opens_none(
        &mut self,
        Unadmitted { peer, opening }: &Unadmitted<Peer, Datagram>,
    ) -> Result<()> {
        ensure!(!self.flow_admits(peer), "the peer is admitted a flow");
        ensure!(self.relay(peer, opening) == Relay::Dropped, "a flow opened beyond what the gate admits");
        ensure!(self.flow_route(peer).is_none(), "a dropped datagram opened a flow");
        Ok(())
    }
}

/// How another site's page is told apart, and a site answered at its own origin, over any
/// interpreter of senders and site origins.
#[ext(name = CrossSiteLaws, defunc(via = laws))]
pub impl<This, Request, Site, Origin> This
where
    This: SenderAlg<Request = Request, Site = Site, Origin = Origin> + SiteOriginsAlg<Site = Site, Origin = Origin>,
    Origin: PartialEq + Debug,
{
    /// A request that only reads is never cross-site, whoever sent it.
    fn reading_is_never_cross_site(&self, Reading(request): &Reading<Request>) -> Result<()> {
        ensure!(!self.arrival_acts(request), "the request acts");
        ensure!(!self.sent_cross_site(request), "a request that reads was cross-site");
        Ok(())
    }

    /// A form body that acts is cross-site, whoever sent it.
    fn a_form_body_that_acts_is_cross_site(&self, ActingForm(request): &ActingForm<Request>) -> Result<()> {
        ensure!(self.arrival_acts(request) && self.arrival_form_only(request), "the request is no acting form");
        ensure!(self.sent_cross_site(request), "an acting form was not cross-site");
        Ok(())
    }

    /// A request that acts, sent by the site itself or by no page, is not cross-site,
    /// and one sent from another origin is unless it is the site's own or one the site allows.
    fn acting_from_another_origin_is_cross_site_unless_own_or_allowed(
        &self,
        Acting(request): &Acting<Request>,
    ) -> Result<()> {
        ensure!(self.arrival_acts(request) && !self.arrival_form_only(request), "the request is no acting call");
        let site = self.arrival_site(request);
        let expected = match self.arrival_sender(request) {
            Sender::Nobody | Sender::Itself => false,
            Sender::Elsewhere(None) => true,
            Sender::Elsewhere(Some(origin)) => {
                self.site_own_origin(&site).as_ref() != Some(&origin) && !self.site_origin_allowed(&site, &origin)
            }
        };
        ensure!(self.sent_cross_site(request) == expected, "a sender was told apart otherwise than its origin says");
        Ok(())
    }

    /// A request is answered at the origin its site is configured with, and served
    /// only when it has one.
    fn a_request_is_answered_at_its_sites_configured_origin(&self, AtSite(request): &AtSite<Request>) -> Result<()> {
        let configured = self.site_own_origin(&self.arrival_site(request));
        ensure!(self.arrival_served_at(request) == configured.is_some(), "a site was served without its origin");
        ensure!(self.arrival_origin(request) == configured, "a request was answered at an origin it named");
        Ok(())
    }
}
