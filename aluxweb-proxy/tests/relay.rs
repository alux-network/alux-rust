//! Holds two plain relays to the laws: flows from ports to the applications a datagram's first
//! word names, and flows from numbered peers to the route a datagram's first byte names.

use alux_laws_check::{CaseLawsExt as _, SubjectLawsExt as _};
use aluxweb_proxy::{DatagramAlg, FlowsAlg, Opening, Reopening, Unadmitted, Unnamed, relay_laws};
use std::collections::{BTreeMap, HashMap};

/// Keeps `chat` and `meet` and nothing else, admitting no flow to ports from 6000.
#[derive(Default)]
struct Words(HashMap<u16, &'static str>);

impl DatagramAlg for Words {
    type Datagram = &'static str;
    type Route = &'static str;

    fn datagram_route(&self, datagram: &&'static str) -> Option<&'static str> {
        ["chat", "meet"].into_iter().find(|route| datagram.split(' ').next() == Some(route))
    }
}

impl FlowsAlg for Words {
    type Peer = u16;
    type Route = &'static str;

    fn flow_route(&self, peer: &u16) -> Option<&'static str> {
        self.0.get(peer).copied()
    }

    fn flow_admits(&self, peer: &u16) -> bool {
        *peer < 6000
    }

    fn flow_open(&mut self, peer: &u16, route: &&'static str) {
        self.0.insert(*peer, route);
    }

    fn flow_end(&mut self, peer: &u16) {
        self.0.remove(peer);
    }
}

/// Names a route by a datagram's nonzero first byte, admitting at most two flows at once.
#[derive(Default)]
struct Bytes(BTreeMap<char, u8>);

impl DatagramAlg for Bytes {
    type Datagram = Vec<u8>;
    type Route = u8;

    fn datagram_route(&self, datagram: &Vec<u8>) -> Option<u8> {
        datagram.first().copied().filter(|route| *route != 0)
    }
}

impl FlowsAlg for Bytes {
    type Peer = char;
    type Route = u8;

    fn flow_route(&self, peer: &char) -> Option<u8> {
        self.0.get(peer).copied()
    }

    fn flow_admits(&self, peer: &char) -> bool {
        self.0.contains_key(peer) || self.0.len() < 2
    }

    fn flow_open(&mut self, peer: &char, route: &u8) {
        self.0.insert(*peer, *route);
    }

    fn flow_end(&mut self, peer: &char) {
        self.0.remove(peer);
    }
}

#[test]
fn words_obey_the_relay_laws() {
    Words::default
        .check()
        .input(Opening { peer: 5000_u16, opening: "chat hello", later: "meet hello" })
        .input(Unnamed { peer: 5000_u16, datagram: "mail hello" })
        .input(Reopening { peer: 5000_u16, opening: "chat hello", unnamed: "media" })
        .input(Unadmitted { peer: 6000_u16, opening: "chat hello" })
        .obeys(relay_laws());
}

/// Bytes are checked with no flow open, and with two open already, so no other is admitted.
#[test]
fn bytes_obey_the_relay_laws() {
    vec![false, true]
        .check_each(|full: &bool| Bytes(if *full { BTreeMap::from([('a', 1), ('b', 2)]) } else { BTreeMap::new() }))
        .inputs_each(|full: &bool| {
            if *full { vec![] } else { vec![Opening { peer: 'a', opening: vec![7_u8, 1], later: vec![0_u8] }] }
        })
        .inputs_each(|full: &bool| if *full { vec![] } else { vec![Unnamed { peer: 'a', datagram: Vec::<u8>::new() }] })
        .inputs_each(|full: &bool| {
            if *full { vec![] } else { vec![Reopening { peer: 'a', opening: vec![7_u8], unnamed: vec![0_u8, 7] }] }
        })
        .inputs_each(|full: &bool| if *full { vec![Unadmitted { peer: 'c', opening: vec![7_u8] }] } else { vec![] })
        .obeys(relay_laws());
}
