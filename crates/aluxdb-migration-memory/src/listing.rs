use aluxdb_migration::{BaselineState, MigrationSyntaxAlg};
use std::marker::PhantomData;

/// Reads a plan declared over `Context` without running any step.
pub struct MigrationListing<Context, Error>(PhantomData<fn(&mut Context) -> Error>);

/// Describes one declared migration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MigrationEntry {
    /// Names the migration.
    pub id: &'static str,
    /// Tells whether the migration is a squashed baseline.
    pub baseline: bool,
}

impl<Context, Error> MigrationListing<Context, Error> {
    /// Builds the listing interpreter.
    pub fn new() -> Self {
        Self(PhantomData)
    }
}

impl<Context, Error> Default for MigrationListing<Context, Error> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Context, Error> MigrationSyntaxAlg for MigrationListing<Context, Error> {
    type Migration = MigrationEntry;
    type Id = &'static str;
    type Context = Context;
    type Error = Error;

    fn migration_named(&self, id: &'static str) -> &'static str {
        id
    }

    fn migration(&self, id: &'static str, _step: fn(&mut Context) -> Result<(), Error>) -> MigrationEntry {
        MigrationEntry { id, baseline: false }
    }

    fn migration_baseline(
        &self,
        id: &'static str,
        _step: fn(&mut Context) -> Result<(), Error>,
        _evidence: fn(&Context) -> Result<BaselineState, Error>,
    ) -> MigrationEntry {
        MigrationEntry { id, baseline: true }
    }
}
