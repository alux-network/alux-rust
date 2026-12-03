//! Holds the reference migrator to every law `aluxdb-migration` states.

use alux_laws_check::SubjectLawsExt as _;
use aluxdb_migration::{MigrationProbeAlg, migration_laws};
use aluxdb_migration_memory::ReferenceMigrator;
use anyhow::{Result, bail};

/// Counts committed probe facts.
#[derive(Clone, Default)]
struct Probes(usize);

impl MigrationProbeAlg for Probes {
    type Error = anyhow::Error;

    fn probe_run(&mut self) -> Result<()> {
        self.0 += 1;
        Ok(())
    }

    fn probe_fail(&mut self) -> Result<()> {
        self.probe_run()?;
        bail!("probe failed")
    }

    fn probe_runs(&self) -> usize {
        self.0
    }
}

#[test]
fn the_reference_migrator_obeys_the_migration_laws() {
    (|| ReferenceMigrator::new(Probes::default())).check().obeys(migration_laws());
}
