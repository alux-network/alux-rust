//! Holds the in-memory origins to every law `aluxweb-origin` states.

use alux_ext::ext;
use alux_laws::LawsCompositionExt as _;
use alux_laws_check::{Fresh, Run, SubjectLawsExt as _};
use aluxweb_origin::{OriginAlg, SchemeAlg, origin_laws, web_schemes_laws};
use aluxweb_origin_memory::Origins;

/// The schemes, hosts, ports, and origins every law is asked about: each scheme at its own port
/// and another, at a name, a dotted name, and an IPv6 address, and under every other scheme.
#[ext(name = OriginTestData)]
impl<This, S, Origin> This
where
    This: Fn() -> S,
    S: OriginAlg<Origin = Origin, Scheme = &'static str> + SchemeAlg<Scheme = &'static str> + 'static,
    Origin: Clone + 'static,
{
    fn with_origin_data(self, schemes: &[&'static str]) -> Run<(), Fresh<This>> {
        let this = self();
        let placed: Vec<_> = schemes
            .iter()
            .flat_map(|scheme| ["localhost", "chat.example", "[::1]"].map(|host| (*scheme, host)))
            .flat_map(|(scheme, host)| {
                [this.scheme_default_port(&scheme), 8443].map(|port| (scheme, host.to_owned(), port))
            })
            .collect();
        let origins: Vec<_> = placed.iter().map(|(scheme, host, port)| this.origin_make(scheme, host, *port)).collect();
        let distinguished: Vec<_> = placed
            .iter()
            .flat_map(|(scheme, host, port)| schemes.iter().map(move |other| (*scheme, *other, host.clone(), *port)))
            .collect();
        let moved: Vec<_> =
            origins.iter().flat_map(|origin| schemes.iter().map(move |other| (origin.clone(), *other))).collect();
        let schemes = schemes.to_vec();
        self.check().inputs(|| schemes).inputs(|| placed).inputs(|| origins).inputs(|| distinguished).inputs(|| moved)
    }
}

/// Interprets origins as tuples, naming `ftp`, at 21 with no pair, beside the web's schemes in
/// the clear, so the laws are seen to hold of other schemes and another carrier.
struct WithFtp;

impl SchemeAlg for WithFtp {
    type Scheme = &'static str;

    fn scheme_named(&self, name: &str) -> Option<&'static str> {
        ["http", "ws", "ftp"].into_iter().find(|known| known.eq_ignore_ascii_case(name))
    }

    fn scheme_name(&self, scheme: &&'static str) -> String {
        (*scheme).to_owned()
    }

    fn scheme_secure(&self, _: &&'static str) -> bool {
        false
    }

    fn scheme_default_port(&self, scheme: &&'static str) -> u16 {
        if *scheme == "ftp" { 21 } else { 80 }
    }

    fn scheme_paired(&self, scheme: &&'static str) -> Option<&'static str> {
        match *scheme {
            "http" => Some("ws"),
            "ws" => Some("http"),
            _ => None,
        }
    }
}

impl OriginAlg for WithFtp {
    type Origin = (&'static str, String, u16);
    type Scheme = &'static str;

    fn origin_make(&self, scheme: &'static str, host: &str, port: u16) -> (&'static str, String, u16) {
        (scheme, host.to_owned(), port)
    }

    fn origin_scheme(&self, origin: &(&'static str, String, u16)) -> &'static str {
        origin.0
    }

    fn origin_host(&self, origin: &(&'static str, String, u16)) -> String {
        origin.1.clone()
    }

    fn origin_port(&self, origin: &(&'static str, String, u16)) -> u16 {
        origin.2
    }
}

#[test]
fn the_web_obeys_every_law_of_origins() {
    (|| Origins).with_origin_data(&["http", "https", "ws", "wss"]).obeys(origin_laws().join(web_schemes_laws()));
}

#[test]
fn another_interpretation_obeys_every_law_of_origins() {
    (|| WithFtp).with_origin_data(&["http", "ws", "ftp"]).obeys(origin_laws());
}
