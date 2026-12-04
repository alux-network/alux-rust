use alux_ext::ext;

/// Interprets schemes: how an origin is reached. The schemes, and what each means, are the
/// interpreter's; any interpretation may name more, or fewer.
pub trait SchemeAlg {
    /// A scheme, as the interpreter holds it.
    type Scheme;

    /// Returns the scheme of the name, in any letter case; none for a name the interpretation
    /// does not know.
    fn scheme_named(&self, name: &str) -> Option<Self::Scheme>;

    /// Returns the scheme's name, lowercase.
    fn scheme_name(&self, scheme: &Self::Scheme) -> String;

    /// Tells whether the scheme runs over TLS.
    fn scheme_secure(&self, scheme: &Self::Scheme) -> bool;

    /// Returns the port the scheme takes when an origin names none.
    fn scheme_default_port(&self, scheme: &Self::Scheme) -> u16;

    /// Returns the scheme that reaches the same origin another way with the same security, such
    /// as a WebSocket's for HTTP's; none for a scheme with no such pair.
    fn scheme_paired(&self, scheme: &Self::Scheme) -> Option<Self::Scheme>;
}

/// Names the web's schemes as terms of the interpreter's carrier: HTTP and WebSocket, each in the
/// clear and over TLS.
pub trait WebSchemesAlg {
    /// A scheme, as the interpreter holds it.
    type Scheme;

    /// Returns HTTP in the clear.
    fn scheme_http(&self) -> Self::Scheme;

    /// Returns HTTP over TLS.
    fn scheme_https(&self) -> Self::Scheme;

    /// Returns a WebSocket in the clear.
    fn scheme_ws(&self) -> Self::Scheme;

    /// Returns a WebSocket over TLS.
    fn scheme_wss(&self) -> Self::Scheme;
}

/// Derives which of the web's schemes a scheme is, from the four terms alone.
#[ext(name = WebSchemeExt)]
pub impl<This, Scheme> This
where
    This: WebSchemesAlg<Scheme = Scheme>,
    Scheme: PartialEq,
{
    /// Returns HTTP over TLS when asked to be secure, and in the clear otherwise.
    fn scheme_http_over(&self, secure: bool) -> Scheme {
        if secure { self.scheme_https() } else { self.scheme_http() }
    }

    /// Tells whether the scheme is HTTP's, in the clear or over TLS.
    fn scheme_is_http(&self, scheme: &Scheme) -> bool {
        *scheme == self.scheme_http() || *scheme == self.scheme_https()
    }

    /// Tells whether the scheme is a WebSocket's, in the clear or over TLS.
    fn scheme_is_websocket(&self, scheme: &Scheme) -> bool {
        *scheme == self.scheme_ws() || *scheme == self.scheme_wss()
    }
}
