use crate::HttpEvidence;
use aluxweb_acme_ca::AcmeCa;
use anyhow::{Context as _, Result};
use std::fs;
use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;
use time::Duration;

/// Names the files, in the data directory, holding the authority's certificate and key.
const AUTHORITY: &str = "ca.pem";
const AUTHORITY_KEY: &str = "ca-key.pem";

/// Opens the authority kept in `directory`, or makes one named `name` and keeps it there, so the
/// root a trust store accepted stays the same across restarts.
///
/// # Errors
/// Fails when the kept authority cannot be read, or a new one cannot be made or kept.
pub fn authority_open(
    directory: &Path,
    name: &str,
    zones: &[&str],
    validity: Duration,
    evidence: HttpEvidence,
) -> Result<AcmeCa<HttpEvidence>> {
    let (certificate, key) = (directory.join(AUTHORITY), directory.join(AUTHORITY_KEY));
    if let (Ok(certificate), Ok(key)) = (fs::read_to_string(&certificate), fs::read_to_string(&key)) {
        return AcmeCa::from_pem(&certificate, &key, zones, validity, evidence).context("reading the kept authority");
    }
    let authority = AcmeCa::new(name, zones, validity, evidence).context("making an authority")?;
    fs::create_dir_all(directory).with_context(|| format!("creating {}", directory.display()))?;
    write(&key, authority.key_pem().as_bytes(), 0o600)?;
    write(&certificate, authority.authority_pem().as_bytes(), 0o644)?;
    tracing::info!("made the authority {name}; trust {} to accept what it signs", certificate.display());
    Ok(authority)
}

fn write(path: &Path, contents: &[u8], mode: u32) -> Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
        .with_context(|| format!("creating {}", path.display()))?;
    file.write_all(contents).with_context(|| format!("writing {}", path.display()))
}
