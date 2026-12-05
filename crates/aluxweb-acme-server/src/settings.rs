use anyhow::{Context as _, Result};
use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;
use time::Duration;

/// States how the authority is served; each field reads one environment variable.
pub(crate) struct Settings {
    /// `ACME_BIND`; `127.0.0.1:14000`.
    pub(crate) bind: SocketAddr,
    /// `ACME_BASE_URL`, the URL clients reach the surface at; `http://{bind}`.
    pub(crate) base_url: String,
    /// `ACME_DATA_DIR`, where the authority's certificate and key are kept; `./data/acme`.
    pub(crate) data_dir: PathBuf,
    /// `ACME_NAME`, the authority's name in its certificate.
    pub(crate) name: String,
    /// `ACME_ZONES`, comma-separated zones it certifies names in; none certifies any name.
    pub(crate) zones: Vec<String>,
    /// `ACME_VALIDITY_DAYS`, how long a certificate it signs is valid; 90.
    pub(crate) validity: Duration,
    /// `ACME_CHALLENGE_ADDRESS`, one address every HTTP-01 check goes to, asking for the name in
    /// `Host`; none.
    pub(crate) challenge_address: Option<SocketAddr>,
    /// `ACME_CHALLENGE_PORT`, the port a name is checked at without a challenge address; 80.
    pub(crate) challenge_port: u16,
}

impl Settings {
    pub(crate) fn from_env() -> Result<Self> {
        let read = |name: &str| env::var(name).ok().filter(|value| !value.trim().is_empty());
        let bind: SocketAddr =
            read("ACME_BIND").as_deref().unwrap_or("127.0.0.1:14000").parse().context("ACME_BIND")?;
        let base_url = read("ACME_BASE_URL").unwrap_or_else(|| format!("http://{bind}"));
        let challenge_address = read("ACME_CHALLENGE_ADDRESS")
            .map(|address| address.parse())
            .transpose()
            .context("ACME_CHALLENGE_ADDRESS")?;
        Ok(Self {
            bind,
            base_url,
            data_dir: read("ACME_DATA_DIR").map_or_else(|| PathBuf::from("data/acme"), PathBuf::from),
            name: read("ACME_NAME").unwrap_or_else(|| "ACME development CA".to_owned()),
            zones: read("ACME_ZONES")
                .unwrap_or_default()
                .split(',')
                .map(|zone| zone.trim().to_owned())
                .filter(|zone| !zone.is_empty())
                .collect(),
            validity: Duration::days(
                read("ACME_VALIDITY_DAYS").map_or(Ok(90), |days| days.parse()).context("ACME_VALIDITY_DAYS")?,
            ),
            challenge_address,
            challenge_port: read("ACME_CHALLENGE_PORT")
                .map_or(Ok(80), |port| port.parse())
                .context("ACME_CHALLENGE_PORT")?,
        })
    }
}
