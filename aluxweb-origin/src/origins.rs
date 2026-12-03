use crate::SchemeAlg;
use alux_ext::ext;

/// Interprets web origins: makes one from a scheme, a host, and a port, and observes each of the
/// three back. The carriers are the interpreter's: a value, a string, a row.
pub trait OriginAlg {
    /// An origin, as the interpreter holds it.
    type Origin;
    /// A scheme, as the interpreter holds it.
    type Scheme;

    /// Makes the origin of the scheme, the host, lowercase with an IPv6 address in brackets, and
    /// the port.
    fn origin_make(&self, scheme: Self::Scheme, host: &str, port: u16) -> Self::Origin;

    /// Returns how the origin is reached.
    fn origin_scheme(&self, origin: &Self::Origin) -> Self::Scheme;

    /// Returns the origin's host, lowercase, an IPv6 address in brackets.
    fn origin_host(&self, origin: &Self::Origin) -> String;

    /// Returns the origin's port.
    fn origin_port(&self, origin: &Self::Origin) -> u16;
}

/// Derives what an origin means from its scheme, host, and port alone, whatever schemes the
/// interpretation names: reading one from text, writing it as a browser sends it and as a `Host`
/// header says, whether it is reached over TLS, and the same host under another scheme.
#[ext(name = OriginExt)]
pub impl<This, Origin, Scheme> This
where
    This: OriginAlg<Origin = Origin, Scheme = Scheme> + SchemeAlg<Scheme = Scheme>,
{
    /// Reads an origin, `scheme://host[:port]`, with nothing after but a `/`. A scheme the
    /// interpretation does not name, an empty host, credentials, a path, a query, a fragment, a
    /// space, or a port that is no number is no origin.
    fn origin_read(&self, text: &str) -> Option<Origin> {
        let (scheme, rest) = text.trim().split_once("://")?;
        self.origin_at(self.scheme_named(scheme)?, rest.strip_suffix('/').unwrap_or(rest))
    }

    /// Reads the origin of an absolute URL: its scheme and authority, whatever path, query, or
    /// fragment follows them.
    fn origin_of_url(&self, url: &str) -> Option<Origin> {
        let (scheme, rest) = url.trim().split_once("://")?;
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        self.origin_at(self.scheme_named(scheme)?, &rest[..end])
    }

    /// Reads the origin at an authority, `host[:port]`, under the scheme, its own port unless the
    /// authority names another.
    fn origin_at(&self, scheme: Scheme, authority: &str) -> Option<Origin> {
        let authority = authority.trim().to_ascii_lowercase();
        if authority.is_empty()
            || authority.contains(['/', '?', '#', '@'])
            || authority.chars().any(char::is_whitespace)
        {
            return None;
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) if !port.contains(']') => (host, port.parse().ok()?),
            _ => (authority.as_str(), self.scheme_default_port(&scheme)),
        };
        (!host.is_empty()).then(|| self.origin_make(scheme, host, port))
    }

    /// Tells whether the origin is at its scheme's own port.
    fn origin_at_own_port(&self, origin: &Origin) -> bool {
        self.origin_port(origin) == self.scheme_default_port(&self.origin_scheme(origin))
    }

    /// Returns the host, with the port only when it is not the scheme's own: what a `Host` header
    /// says, and what a session belongs to.
    fn origin_authority(&self, origin: &Origin) -> String {
        let host = self.origin_host(origin);
        if self.origin_at_own_port(origin) { host } else { format!("{host}:{}", self.origin_port(origin)) }
    }

    /// Returns the origin as a browser sends it in `Origin`: `scheme://authority`.
    fn origin_written(&self, origin: &Origin) -> String {
        format!("{}://{}", self.scheme_name(&self.origin_scheme(origin)), self.origin_authority(origin))
    }

    /// Tells whether the origin is reached over TLS.
    fn origin_secure(&self, origin: &Origin) -> bool {
        self.scheme_secure(&self.origin_scheme(origin))
    }

    /// Returns the same host under the scheme, at the same port, or at the scheme's own when the
    /// origin is at its own scheme's.
    fn origin_with_scheme(&self, origin: &Origin, scheme: Scheme) -> Origin {
        let port =
            if self.origin_at_own_port(origin) { self.scheme_default_port(&scheme) } else { self.origin_port(origin) };
        self.origin_make(scheme, &self.origin_host(origin), port)
    }

    /// Returns the same host reached the paired way, as a WebSocket's for an HTTP origin; none
    /// when its scheme has no pair.
    fn origin_paired(&self, origin: &Origin) -> Option<Origin> {
        let paired = self.scheme_paired(&self.origin_scheme(origin))?;
        Some(self.origin_with_scheme(origin, paired))
    }

    /// Returns the host as TLS names a server: without the brackets around an IPv6 address.
    fn origin_server_name(&self, origin: &Origin) -> String {
        let host = self.origin_host(origin);
        host.strip_prefix('[').and_then(|host| host.strip_suffix(']')).map_or_else(|| host.clone(), str::to_owned)
    }
}
