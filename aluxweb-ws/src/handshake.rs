use alux_ext::ext;
use aluxweb_encoding::Base64Alg;

/// Digests bytes with SHA-1, which only the opening handshake uses.
pub trait Sha1Alg {
    /// Returns the SHA-1 digest of the bytes.
    fn sha1(&self, bytes: &[u8]) -> [u8; 20];
}

/// Names what the opening handshake fixes.
pub trait HandshakeAlg {
    /// Returns the GUID the protocol appends to a client's key before digesting it.
    fn handshake_guid(&self) -> &str;
}

/// Derives the opening handshake: which requests become sessions, and the key that accepts one.
#[ext(name = HandshakeExt)]
pub impl<This> This
where
    This: Sha1Alg + Base64Alg + HandshakeAlg,
{
    /// Returns the `Sec-WebSocket-Accept` value that answers the client's key: its digest with the
    /// protocol's GUID, in base64.
    fn websocket_accept_key(&self, key: &str) -> String {
        self.base64_write(&self.sha1(&[key.as_bytes(), self.handshake_guid().as_bytes()].concat()))
    }

    /// Returns the `Sec-WebSocket-Key` a client sends: its 16 random bytes in base64.
    fn websocket_client_key(&self, nonce: [u8; 16]) -> String {
        self.base64_write(&nonce)
    }

    /// Returns the headers a client sends to ask for a session with the key, beside its own.
    fn websocket_client_headers(&self, key: &str) -> Vec<(String, String)> {
        [
            ("Connection", "Upgrade"),
            ("Upgrade", "websocket"),
            ("Sec-WebSocket-Version", "13"),
            ("Sec-WebSocket-Key", key),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
    }

    /// Tells whether a server's `Sec-WebSocket-Accept` answers the client's key, as a client must
    /// check before it takes the connection as a session.
    fn websocket_accepts(&self, key: &str, accept: &str) -> bool {
        self.websocket_accept_key(key) == accept.trim()
    }

    /// Accepts a request as a WebSocket session, returning the key that accepts it, when it is a
    /// `GET` asking to upgrade its connection to `websocket`, at version 13, with a key of 16
    /// bytes.
    ///
    /// # Errors
    ///
    /// Says why the request does not become a session.
    fn websocket_handshake(&self, upgrade: &Upgrade) -> Result<String, HandshakeRefusal> {
        let header = |name: &str| self.websocket_header(upgrade, name);
        let lists = |name: &str, token: &str| {
            header(name).is_some_and(|value| value.split(',').any(|part| part.trim().eq_ignore_ascii_case(token)))
        };
        if upgrade.method != "GET" || !lists("upgrade", "websocket") || !lists("connection", "upgrade") {
            return Err(HandshakeRefusal::NotAnUpgrade);
        }
        if header("sec-websocket-version").map(str::trim) != Some("13") {
            return Err(HandshakeRefusal::UnsupportedVersion);
        }
        let key = header("sec-websocket-key").map(str::trim).ok_or(HandshakeRefusal::InvalidKey)?;
        if self.base64_read(key).map(|bytes| bytes.len()) != Some(16) {
            return Err(HandshakeRefusal::InvalidKey);
        }
        Ok(self.websocket_accept_key(key))
    }

    /// Returns the value of the request's named header, its name read in any case.
    fn websocket_header<'upgrade>(&self, upgrade: &'upgrade Upgrade, name: &str) -> Option<&'upgrade str> {
        upgrade.headers.iter().find(|(held, _)| held.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }
}

/// Describes a request asking to become a WebSocket session: its method and headers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Upgrade {
    /// The request's method.
    pub method: String,
    /// The request's headers, by name and value.
    pub headers: Vec<(String, String)>,
}

/// Says why a request does not become a WebSocket session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandshakeRefusal {
    /// It is not a `GET` asking to upgrade to `websocket`: an ordinary request.
    NotAnUpgrade,
    /// It asks for a protocol version other than 13.
    UnsupportedVersion,
    /// Its key is not 16 bytes in base64.
    InvalidKey,
}
