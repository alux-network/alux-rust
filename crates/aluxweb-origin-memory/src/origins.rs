use aluxweb_origin::{OriginAlg, OriginExt as _, SchemeAlg, WebSchemesAlg};
use core::fmt::{self, Display, Formatter};

/// Gives the web's schemes by name: HTTP and WebSocket, in the clear and over TLS.
const WEB: [&str; 4] = ["http", "https", "ws", "wss"];

/// Holds an origin of the web as a value: what every specification that keeps an origin keeps.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Origin {
    /// Says how it is reached, by the scheme's name.
    pub scheme: &'static str,
    /// Gives the host, lowercase, an IPv6 address in brackets.
    pub host: String,
    /// Gives the port.
    pub port: u16,
}

/// Interprets origins of the web as [`Origin`] values and their schemes as their names: over
/// TLS for `https` and `wss`, at 443 then, and at 80 otherwise, HTTP and WebSocket paired.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Origins;

impl WebSchemesAlg for Origins {
    type Scheme = &'static str;

    fn scheme_http(&self) -> &'static str {
        "http"
    }

    fn scheme_https(&self) -> &'static str {
        "https"
    }

    fn scheme_ws(&self) -> &'static str {
        "ws"
    }

    fn scheme_wss(&self) -> &'static str {
        "wss"
    }
}

impl SchemeAlg for Origins {
    type Scheme = &'static str;

    fn scheme_named(&self, name: &str) -> Option<&'static str> {
        WEB.into_iter().find(|web| web.eq_ignore_ascii_case(name))
    }

    fn scheme_name(&self, scheme: &&'static str) -> String {
        (*scheme).to_owned()
    }

    fn scheme_secure(&self, scheme: &&'static str) -> bool {
        matches!(*scheme, "https" | "wss")
    }

    fn scheme_default_port(&self, scheme: &&'static str) -> u16 {
        if self.scheme_secure(scheme) { 443 } else { 80 }
    }

    fn scheme_paired(&self, scheme: &&'static str) -> Option<&'static str> {
        match *scheme {
            "http" => Some("ws"),
            "https" => Some("wss"),
            "ws" => Some("http"),
            "wss" => Some("https"),
            _ => None,
        }
    }
}

impl OriginAlg for Origins {
    type Origin = Origin;
    type Scheme = &'static str;

    fn origin_make(&self, scheme: &'static str, host: &str, port: u16) -> Origin {
        Origin { scheme, host: host.to_owned(), port }
    }

    fn origin_scheme(&self, origin: &Origin) -> &'static str {
        origin.scheme
    }

    fn origin_host(&self, origin: &Origin) -> String {
        origin.host.clone()
    }

    fn origin_port(&self, origin: &Origin) -> u16 {
        origin.port
    }
}

/// Writes the origin as a browser sends it.
impl Display for Origin {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&Origins.origin_written(self))
    }
}
