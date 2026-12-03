use alux_ext::ext;
use aluxweb_origin::{OriginAlg, OriginExt as _, SchemeAlg, WebSchemeExt as _, WebSchemesAlg};

/// Names where a WebSocket session is opened, as RFC 6455 states a `ws` or `wss` URI: the origin
/// connected to, over TLS for `wss`, as the interpretation of origins carries it, and the
/// resource the handshake asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebSocketAddress<Origin> {
    /// Gives the origin connected to, its scheme a WebSocket's.
    pub origin: Origin,
    /// Gives the path and query the handshake asks for, `/` when the URI names none.
    pub resource: String,
}

/// Derives WebSocket addresses from origins of the web, whatever carries them.
#[ext(name = WebSocketAddressExt)]
pub impl<This, Origin, Scheme> This
where
    This: OriginAlg<Origin = Origin, Scheme = Scheme> + SchemeAlg<Scheme = Scheme> + WebSchemesAlg<Scheme = Scheme>,
    Scheme: PartialEq,
{
    /// Reads a `ws://` or `wss://` URI; any other scheme, a fragment, or credentials in it, names
    /// no address.
    fn websocket_address(&self, uri: &str) -> Option<WebSocketAddress<Origin>> {
        let (scheme, rest) = uri.trim().split_once("://")?;
        let scheme = self.scheme_named(scheme).filter(|scheme| self.scheme_is_websocket(scheme))?;
        let split = rest.find(['/', '?']).unwrap_or(rest.len());
        let (authority, resource) = rest.split_at(split);
        if resource.contains('#') {
            return None;
        }
        let resource = match resource {
            "" => "/".to_owned(),
            query if query.starts_with('?') => ["/", query].concat(),
            path => path.to_owned(),
        };
        Some(WebSocketAddress { origin: self.origin_at(scheme, authority)?, resource })
    }
}
