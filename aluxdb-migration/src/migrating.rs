use alux_ext::ext;
use std::cmp::Ordering;
use thiserror::Error;

/// Applies identified database transitions once, atomically with their completion records.
pub trait MigrationAlg {
    /// Represents a schema change, data change, or both, possibly a squashed baseline.
    type Migration;
    /// Identifies a migration permanently; plans list identities in increasing order.
    type Id;
    /// Explains why a migration could not complete.
    type Error;

    /// Identifies a migration.
    fn migration_id(&self, migration: &Self::Migration) -> Self::Id;

    /// Tells whether two identities belong to one application namespace: the part of an identity
    /// written `namespace/name` before its slash, or a whole identity written without one.
    fn migration_same_namespace(&self, id: &Self::Id, other: &Self::Id) -> bool;

    /// Checks the completion record and applies or adopts the migration in one atomic step.
    /// Leaves neither changes nor a completion record on failure.
    ///
    /// # Errors
    ///
    /// Returns the step's failure, a refused baseline, or the interpreter's own failure.
    fn migration_apply(&mut self, migration: &Self::Migration) -> Result<MigrationOutcome, Self::Error>;

    /// Lists every completion the database records, from any namespace and any version.
    ///
    /// # Errors
    ///
    /// Returns the interpreter's failure to read its ledger.
    fn migrations_recorded(&self) -> Result<Vec<Self::Id>, Self::Error>;
}

/// Projects the context a migrator applies migrations to, for observing what they changed.
pub trait HasMigrationContextAlg {
    /// Represents what the migrations transform.
    type Context;

    /// Lends the context.
    fn migration_context(&mut self) -> &mut Self::Context;
}

/// Derives what a plan declares, before anything runs.
#[ext(name = MigrationPlanExt)]
pub impl<This, Migration, Id> This
where
    This: MigrationAlg<Migration = Migration, Id = Id>,
    Id: Ord,
{
    /// Identifies each migration of a plan, in plan order.
    fn migration_ids(&self, plan: &[Migration]) -> Vec<Id> {
        plan.iter().map(|migration| self.migration_id(migration)).collect()
    }

    /// Accepts a plan whose identities strictly increase.
    ///
    /// # Errors
    ///
    /// Returns the first duplicate or unordered identity.
    fn migrations_check(&self, plan: &[Migration]) -> Result<(), MigrationRefusal<Id>> {
        let mut ids = plan.iter().map(|migration| self.migration_id(migration));
        let Some(mut before) = ids.next() else {
            return Ok(());
        };
        for after in ids {
            match before.cmp(&after) {
                Ordering::Less => before = after,
                Ordering::Equal => return Err(MigrationRefusal::Duplicate(after)),
                Ordering::Greater => return Err(MigrationRefusal::Unordered { before, after }),
            }
        }
        Ok(())
    }
}

/// Applies plans in order.
#[ext(name = MigrationsExt)]
pub impl<This, Migration, Id, Failure> This
where
    This: MigrationAlg<Migration = Migration, Id = Id, Error = Failure>,
    Id: Ord,
    Failure: From<MigrationRefusal<Id>>,
{
    /// Lists recorded completions in the plan's namespaces that the plan does not declare: a newer
    /// version migrated the database. Completions of other namespaces sharing the database are
    /// not the plan's concern.
    ///
    /// # Errors
    ///
    /// Returns the interpreter's failure to read its ledger.
    fn migrations_unknown(&self, plan: &[Migration]) -> Result<Vec<Id>, Failure> {
        let ids = self.migration_ids(plan);
        let recorded = self.migrations_recorded()?;
        Ok(recorded
            .into_iter()
            .filter(|id| ids.iter().any(|known| self.migration_same_namespace(known, id)))
            .filter(|id| !ids.contains(id))
            .collect())
    }

    /// Checks the plan and refuses a database a newer version migrated, then applies the plan in
    /// order, stopping at the first failure. Keeps migrations completed before the failure, and
    /// answers each migration of the plan with what applying it did, in plan order.
    ///
    /// # Errors
    ///
    /// Returns a refused plan or database, or the first migration's failure.
    fn migrations_apply(&mut self, plan: &[Migration]) -> Result<Vec<(Id, MigrationOutcome)>, Failure> {
        self.migrations_check(plan)?;
        if let Some(unknown) = self.migrations_unknown(plan)?.into_iter().next() {
            return Err(MigrationRefusal::Unknown(unknown).into());
        }
        let mut report = Vec::with_capacity(plan.len());
        for migration in plan {
            let id = self.migration_id(migration);
            report.push((id, self.migration_apply(migration)?));
        }
        Ok(report)
    }
}

/// Classifies an existing database against a squashed baseline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BaselineState {
    /// Holds none of the baseline's state; the baseline runs.
    Fresh,
    /// Already holds the baseline's state; the baseline is recorded without running.
    Matches,
    /// Holds state the baseline does not describe; nothing is recorded or run.
    Incompatible,
}

/// States what applying one migration did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MigrationOutcome {
    /// Ran the transformation and recorded its completion.
    Applied,
    /// Recorded a matching baseline's completion without running it.
    AdoptedBaseline,
    /// Found the completion already recorded and ran nothing.
    AlreadyApplied,
}

/// Explains why a plan or baseline was refused before its transformation ran.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum MigrationRefusal<Id> {
    /// Names an identity listed twice in one plan.
    #[error("migration {0:?} is listed twice")]
    Duplicate(Id),
    /// Names a pair of identities listed out of order.
    #[error("migration {after:?} is listed after {before:?}")]
    Unordered {
        /// Names the identity listed first.
        before: Id,
        /// Names the identity listed after it.
        after: Id,
    },
    /// Names a completion the database records in the plan's namespace that the plan does not
    /// declare: a newer version migrated the database.
    #[error("the database records migration {0:?}, which this version does not know")]
    Unknown(Id),
    /// Names a baseline whose evidence rejects the existing database.
    #[error("the database does not match baseline {0:?}")]
    IncompatibleBaseline(Id),
}
