use alux_ext::ext;

/// Says what becomes of a datagram at the gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Relay<Route> {
    /// It comes from a peer whose flow goes along the route, and follows it there, whatever it
    /// names itself.
    Along(Route),
    /// It names the route, opening its peer's flow along it: it and every later datagram from
    /// that peer go there, until the flow ends.
    Opened(Route),
    /// It comes from a peer with no flow, and names no route the gate keeps or one the gate takes
    /// no more flows from that peer for: it is dropped.
    Dropped,
}

/// Reads which route a datagram names, the way a request names its site.
pub trait DatagramAlg {
    /// A datagram as it arrived.
    type Datagram;
    /// Where a flow goes, such as the media server of one application.
    type Route;

    /// Returns the route among those the gate keeps that the datagram names, such as the
    /// application that granted a STUN binding request's username; none for one naming none.
    fn datagram_route(&self, datagram: &Self::Datagram) -> Option<Self::Route>;
}

/// Keeps the flows the gate relays: each peer's datagrams going along one route.
///
/// Anyone can send a datagram naming a route, so a flow its route never answers costs the gate
/// something for nothing: it ends soon, and only so many unanswered flows open at once, from one
/// peer's address and from everywhere.
pub trait FlowsAlg {
    /// Where datagrams come from, such as an address and port.
    type Peer;
    /// Where a flow goes.
    type Route;

    /// Returns the route the peer's flow goes along, when it has one.
    fn flow_route(&self, peer: &Self::Peer) -> Option<Self::Route>;

    /// Tells whether another flow may open from the peer, within the unanswered flows the gate
    /// keeps from its address and from everywhere.
    fn flow_admits(&self, peer: &Self::Peer) -> bool;

    /// Opens the peer's flow along the route.
    fn flow_open(&mut self, peer: &Self::Peer, route: &Self::Route);

    /// Ends the peer's flow, as when it falls silent or its route never answers; its next datagram
    /// is read afresh.
    fn flow_end(&mut self, peer: &Self::Peer);
}

/// Derives relaying: a datagram from a peer with a flow follows it, so nothing a peer sends later
/// moves it elsewhere; one from any other peer opens a flow along the route it names while the
/// gate admits another flow from it, and is dropped otherwise.
#[ext(name = RelayExt)]
pub impl<This, Peer, Datagram, Route> This
where
    This: DatagramAlg<Datagram = Datagram, Route = Route> + FlowsAlg<Peer = Peer, Route = Route>,
{
    /// Says what becomes of the datagram from the peer, opening its flow when it names a route.
    fn relay(&mut self, peer: &Peer, datagram: &Datagram) -> Relay<Route> {
        if let Some(route) = self.flow_route(peer) {
            return Relay::Along(route);
        }
        match self.datagram_route(datagram) {
            Some(route) if self.flow_admits(peer) => {
                self.flow_open(peer, &route);
                Relay::Opened(route)
            }
            _ => Relay::Dropped,
        }
    }
}
