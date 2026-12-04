use crate::BaselineState;

/// Declares migrations as first-order terms over the context their steps transform.
///
/// A step is a function of the context, usually an extension method a spec states over the
/// context's capabilities; a plan is the ordered list of migrations an extension builds.
pub trait MigrationSyntaxAlg {
    /// Represents one declared migration.
    type Migration;
    /// Identifies a migration permanently.
    type Id;
    /// Represents what a step transforms and a baseline's evidence observes.
    type Context;
    /// Explains why a step or an observation failed.
    type Error;

    /// Names a migration by its identity as written, `namespace/name`.
    fn migration_named(&self, id: &'static str) -> Self::Id;

    /// Declares a migration that runs the step.
    fn migration(&self, id: Self::Id, step: fn(&mut Self::Context) -> Result<(), Self::Error>) -> Self::Migration;

    /// Declares a squashed baseline: the step runs on a fresh database, and the evidence decides
    /// whether an existing database adopts the baseline without running it.
    fn migration_baseline(
        &self,
        id: Self::Id,
        step: fn(&mut Self::Context) -> Result<(), Self::Error>,
        evidence: fn(&Self::Context) -> Result<BaselineState, Self::Error>,
    ) -> Self::Migration;
}
