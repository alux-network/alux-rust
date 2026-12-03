use aluxdb_migration::{
    BaselineState, HasMigrationContextAlg, MigrationAlg, MigrationOutcome, MigrationRefusal, MigrationSyntaxAlg,
};
use anyhow::Result;

/// Applies plans to a cloneable in-memory context, keeping completions in an in-memory ledger.
pub struct ReferenceMigrator<Context> {
    /// Holds the state the steps transform.
    pub context: Context,
    ledger: Vec<&'static str>,
}

/// Holds one migration declared for the reference interpreter.
pub struct ReferenceMigration<Context> {
    id: &'static str,
    step: fn(&mut Context) -> Result<()>,
    evidence: Option<fn(&Context) -> Result<BaselineState>>,
}

impl<Context> ReferenceMigrator<Context> {
    /// Starts with the context and an empty ledger.
    pub fn new(context: Context) -> Self {
        Self { context, ledger: Vec::new() }
    }
}

impl<Context> MigrationSyntaxAlg for ReferenceMigrator<Context> {
    type Migration = ReferenceMigration<Context>;
    type Id = &'static str;
    type Context = Context;
    type Error = anyhow::Error;

    fn migration_named(&self, id: &'static str) -> &'static str {
        id
    }

    fn migration(&self, id: &'static str, step: fn(&mut Context) -> Result<()>) -> ReferenceMigration<Context> {
        ReferenceMigration { id, step, evidence: None }
    }

    fn migration_baseline(
        &self,
        id: &'static str,
        step: fn(&mut Context) -> Result<()>,
        evidence: fn(&Context) -> Result<BaselineState>,
    ) -> ReferenceMigration<Context> {
        ReferenceMigration { id, step, evidence: Some(evidence) }
    }
}

impl<Context> HasMigrationContextAlg for ReferenceMigrator<Context> {
    type Context = Context;

    fn migration_context(&mut self) -> &mut Context {
        &mut self.context
    }
}

impl<Context> MigrationAlg for ReferenceMigrator<Context>
where
    Context: Clone,
{
    type Migration = ReferenceMigration<Context>;
    type Id = &'static str;
    type Error = anyhow::Error;

    fn migration_id(&self, migration: &ReferenceMigration<Context>) -> &'static str {
        migration.id
    }

    fn migration_same_namespace(&self, id: &&'static str, other: &&'static str) -> bool {
        namespace(id) == namespace(other)
    }

    fn migration_apply(&mut self, migration: &ReferenceMigration<Context>) -> Result<MigrationOutcome> {
        if self.ledger.contains(&migration.id) {
            return Ok(MigrationOutcome::AlreadyApplied);
        }
        let snapshot = self.context.clone();
        let outcome = match migration.evidence.map(|observe| observe(&self.context)).transpose()? {
            Some(BaselineState::Matches) => MigrationOutcome::AdoptedBaseline,
            Some(BaselineState::Incompatible) => Err(MigrationRefusal::IncompatibleBaseline(migration.id))?,
            Some(BaselineState::Fresh) | None => {
                if let Err(error) = (migration.step)(&mut self.context) {
                    self.context = snapshot;
                    return Err(error);
                }
                MigrationOutcome::Applied
            }
        };
        self.ledger.push(migration.id);
        Ok(outcome)
    }

    fn migrations_recorded(&self) -> Result<Vec<&'static str>> {
        Ok(self.ledger.clone())
    }
}

/// Returns the application namespace of an identity written `namespace/name`.
fn namespace(id: &str) -> &str {
    id.split_once('/').map_or(id, |(namespace, _)| namespace)
}
