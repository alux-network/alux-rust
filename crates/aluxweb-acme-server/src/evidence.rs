use aluxweb_acme::{AcmeChallenge, AcmeChallengeKind, AcmeEvidenceAlg};
use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs as _};
use std::time::Duration;

/// Bounds how long one HTTP-01 check waits to connect, send, and read.
const CHECK_FOR: Duration = Duration::from_secs(5);

/// Bounds the answer read from a name, which a key authorization is far shorter than.
const ANSWER_BYTES: u64 = 16 * 1024;

/// Checks HTTP-01 challenges as public authorities do: fetches
/// `http://{name}/.well-known/acme-challenge/{token}` and reads what the name presents there.
///
/// `reach` sends every check to one address instead of the name's own, still asking for the name
/// in `Host`, for names that resolve to no address, such as `*.localhost` served at one port.
pub struct HttpEvidence {
    reach: Option<SocketAddr>,
    port: u16,
}

impl HttpEvidence {
    /// Checks names at `port` of their own addresses, or all at `reach` when given.
    #[must_use]
    pub fn new(reach: Option<SocketAddr>, port: u16) -> Self {
        Self { reach, port }
    }

    fn connect(&self, name: &str) -> std::io::Result<TcpStream> {
        let addresses: Vec<SocketAddr> = match self.reach {
            Some(address) => vec![address],
            None => (name, self.port).to_socket_addrs()?.collect(),
        };
        let mut failure = std::io::Error::other(format!("{name} has no address"));
        for address in addresses {
            match TcpStream::connect_timeout(&address, CHECK_FOR) {
                Ok(stream) => return Ok(stream),
                Err(error) => failure = error,
            }
        }
        Err(failure)
    }

    /// Fetches the challenge's answer, or says why none was found.
    fn fetch(&self, challenge: &AcmeChallenge) -> Result<String, String> {
        let mut stream = self.connect(&challenge.name).map_err(|error| error.to_string())?;
        stream.set_read_timeout(Some(CHECK_FOR)).map_err(|error| error.to_string())?;
        stream.set_write_timeout(Some(CHECK_FOR)).map_err(|error| error.to_string())?;
        let request = format!(
            "GET /.well-known/acme-challenge/{} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
            challenge.token, challenge.name
        );
        stream.write_all(request.as_bytes()).map_err(|error| error.to_string())?;
        let mut answer = Vec::new();
        stream.take(ANSWER_BYTES).read_to_end(&mut answer).map_err(|error| error.to_string())?;
        let answer = String::from_utf8_lossy(&answer);
        let (head, body) = answer.split_once("\r\n\r\n").ok_or("the answer has no body")?;
        let status = head.lines().next().unwrap_or_default();
        if status.split_whitespace().nth(1) != Some("200") {
            return Err(format!("the name answered {status}"));
        }
        Ok(body.trim().to_owned())
    }
}

impl AcmeEvidenceAlg for HttpEvidence {
    /// Returns the answer the name serves for an HTTP-01 challenge; DNS-01 is not checked.
    fn presented(&self, challenge: &AcmeChallenge) -> Vec<String> {
        if challenge.kind != AcmeChallengeKind::Http {
            return Vec::new();
        }
        match self.fetch(challenge) {
            Ok(answer) => vec![answer],
            Err(why) => {
                tracing::info!(name = challenge.name, %why, "a challenge was not met");
                Vec::new()
            }
        }
    }
}
