//! Runs an ACME certificate authority; every setting is an environment variable, see the README.

mod settings;

use aluxweb_acme_http::AcmeServer;
use aluxweb_acme_server::{HttpEvidence, ROOT_PATH, acme_serve, authority_open};
use anyhow::{Context as _, Result};
use settings::Settings;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    let settings = Settings::from_env()?;
    let zones: Vec<&str> = settings.zones.iter().map(String::as_str).collect();
    let evidence = HttpEvidence::new(settings.challenge_address, settings.challenge_port);
    let authority = authority_open(&settings.data_dir, &settings.name, &zones, settings.validity, evidence)?;
    let server = Arc::new(AcmeServer::new(authority, &settings.base_url));
    let listener = TcpListener::bind(settings.bind).await.with_context(|| format!("binding {}", settings.bind))?;
    tracing::info!(
        directory = server.directory_url(),
        root = format!("{}{ROOT_PATH}", settings.base_url.trim_end_matches('/')),
        zones = ?settings.zones,
        "serving ACME"
    );
    acme_serve(listener, server).await;
    Ok(())
}
