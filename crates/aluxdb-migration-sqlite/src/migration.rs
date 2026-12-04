use aluxdb_migration::BaselineState;
use anyhow::Result;

/// Holds one declared migration: its permanent ID, its step, and a baseline's evidence.
pub struct SqliteMigration<Context> {
    /// Names this transformation permanently across application versions.
    pub id: String,
    /// Transforms the database inside the migrator's transaction.
    pub step: fn(&mut Context) -> Result<()>,
    /// Classifies an existing database when this migration is a squashed baseline.
    pub evidence: Option<fn(&Context) -> Result<BaselineState>>,
}
