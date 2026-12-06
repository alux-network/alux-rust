use crate::{DatagramAlg, FlowsAlg, Relay, RelayExt};
use alux_ext::ext;
use alux_laws::laws;
use anyhow::{Result, bail, ensure};
use core::fmt::Debug;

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
