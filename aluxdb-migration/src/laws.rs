use crate::{
    BaselineState, HasMigrationContextAlg, MigrationAlg, MigrationOutcome, MigrationPlanExt as _, MigrationRefusal,
    MigrationSyntaxAlg, MigrationsExt as _,
};
use alux_ext::ext;
use alux_laws::laws;
use anyhow::{Result, anyhow, ensure};
use std::fmt::Debug;

/// Gives the laws an observable step: each committed run leaves one probe fact in the database.
pub trait MigrationProbeAlg {
    /// Explains why a probe step failed.
    type Error;

    /// Writes one probe fact.
    ///
    /// # Errors
    ///
    /// Returns the context's failure to write.
    fn probe_run(&mut self) -> Result<(), Self::Error>;

    /// Writes one probe fact and then fails.
    ///
    /// # Errors
    ///
    /// Always returns a failure, after writing.
    fn probe_fail(&mut self) -> Result<(), Self::Error>;

    /// Counts the committed probe facts.
    fn probe_runs(&self) -> usize;
}

/// What every migrator must do; each law expects a fresh database.
#[ext(name = MigrationLaws, defunc(via = laws))]
pub impl<This, Migration, Context, StepFailure, Id, Failure> This
where
    This: MigrationSyntaxAlg<Migration = Migration, Id = Id, Context = Context, Error = StepFailure>
        + MigrationAlg<Migration = Migration, Id = Id, Error = Failure>
        + HasMigrationContextAlg<Context = Context>,
    Context: MigrationProbeAlg<Error = StepFailure>,
    Id: Ord + Clone + Debug,
    Failure: From<MigrationRefusal<Id>> + Debug,
{
    /// Runs a plan once, replays nothing, and runs only appended migrations.
    fn migrations_run_once_in_order(&mut self) -> Result<()> {
        let plan = [
            self.migration(self.migration_named("m1"), Context::probe_run),
            self.migration(self.migration_named("m2"), Context::probe_run),
        ];
        let report = self.migrations_apply(&plan).map_err(|e| anyhow!("the store refused: {e:?}"))?;
        ensure!(
            outcomes(&report, MigrationOutcome::Applied) == self.migration_ids(&plan),
            "a fresh plan runs every migration in order"
        );
        let report = self.migrations_apply(&plan).map_err(|e| anyhow!("the store refused: {e:?}"))?;
        ensure!(
            outcomes(&report, MigrationOutcome::AlreadyApplied) == self.migration_ids(&plan)
                && outcomes(&report, MigrationOutcome::Applied).is_empty(),
            "a replay runs nothing"
        );
        let appended = [
            self.migration(self.migration_named("m1"), Context::probe_run),
            self.migration(self.migration_named("m2"), Context::probe_run),
            self.migration(self.migration_named("m3"), Context::probe_run),
        ];
        let report = self.migrations_apply(&appended).map_err(|e| anyhow!("the store refused: {e:?}"))?;
        ensure!(
            outcomes(&report, MigrationOutcome::Applied) == self.migration_ids(&appended[2..]),
            "an appended plan runs only the new migration"
        );
        ensure!(self.migration_context().probe_runs() == 3, "each migration runs exactly once");
        Ok(())
    }

    /// Refuses a database whose namespace records a migration the plan does not declare, and
    /// ignores completions of other namespaces.
    fn unknown_recorded_migrations_refuse(&mut self) -> Result<()> {
        let newer = [
            self.migration(self.migration_named("law/1"), Context::probe_run),
            self.migration(self.migration_named("law/2"), Context::probe_run),
        ];
        self.migrations_apply(&newer).map_err(|e| anyhow!("the store refused: {e:?}"))?;
        let older = [self.migration(self.migration_named("law/1"), Context::probe_run)];
        ensure!(self.migrations_apply(&older).is_err(), "an older plan refuses a newer database");
        let other = [self.migration(self.migration_named("other/1"), Context::probe_run)];
        let report = self.migrations_apply(&other).map_err(|e| anyhow!("the store refused: {e:?}"))?;
        ensure!(
            outcomes(&report, MigrationOutcome::Applied).len() == 1,
            "another namespace ignores this one's completions"
        );
        ensure!(self.migration_context().probe_runs() == 3, "a refused plan runs nothing");
        Ok(())
    }

    /// Tells namespaces apart by the name before the slash: each id shares its own, ids under
    /// one name share it both ways, and ids under two names do not.
    fn namespaces_are_named_before_the_slash(&mut self) -> Result<()> {
        let (first, second, other) =
            (self.migration_named("law/1"), self.migration_named("law/2"), self.migration_named("other/1"));
        ensure!(self.migration_same_namespace(&first, &first), "an id is outside its own namespace");
        ensure!(
            self.migration_same_namespace(&first, &second) && self.migration_same_namespace(&second, &first),
            "ids under one name are in two namespaces"
        );
        ensure!(
            !self.migration_same_namespace(&first, &other) && !self.migration_same_namespace(&other, &first),
            "ids under two names share a namespace"
        );
        Ok(())
    }

    /// Records each migration that ran, and nothing a refused plan declared.
    fn the_ledger_records_what_ran(&mut self) -> Result<()> {
        let plan = [
            self.migration(self.migration_named("law/1"), Context::probe_run),
            self.migration(self.migration_named("law/2"), Context::probe_run),
        ];
        self.migrations_apply(&plan).map_err(|e| anyhow!("the store refused: {e:?}"))?;
        let recorded = self.migrations_recorded().map_err(|e| anyhow!("the store refused: {e:?}"))?;
        ensure!(recorded == self.migration_ids(&plan), "the ledger records {recorded:?}");
        let unordered = [
            self.migration(self.migration_named("law/4"), Context::probe_run),
            self.migration(self.migration_named("law/3"), Context::probe_run),
        ];
        ensure!(self.migrations_apply(&unordered).is_err(), "an unordered plan ran");
        let recorded = self.migrations_recorded().map_err(|e| anyhow!("the store refused: {e:?}"))?;
        ensure!(recorded == self.migration_ids(&plan), "a refused plan was recorded");
        Ok(())
    }

    /// Rejects duplicate and unordered plans before running anything.
    fn invalid_plans_run_nothing(&mut self) -> Result<()> {
        let unordered = [
            self.migration(self.migration_named("m2"), Context::probe_run),
            self.migration(self.migration_named("m1"), Context::probe_run),
        ];
        ensure!(self.migrations_apply(&unordered).is_err(), "an unordered plan is refused");
        let duplicate = [
            self.migration(self.migration_named("m1"), Context::probe_run),
            self.migration(self.migration_named("m1"), Context::probe_run),
        ];
        ensure!(self.migrations_apply(&duplicate).is_err(), "a duplicate plan is refused");
        ensure!(self.migration_context().probe_runs() == 0, "a refused plan runs nothing");
        let report = self.migrations_apply(&unordered[1..]).map_err(|e| anyhow!("the store refused: {e:?}"))?;
        ensure!(outcomes(&report, MigrationOutcome::Applied).len() == 1, "a refused plan records nothing");
        Ok(())
    }

    /// Rolls back a failed migration, keeps earlier completions, skips later ones, and retries.
    fn failure_rolls_back_and_stops(&mut self) -> Result<()> {
        let failing = [
            self.migration(self.migration_named("m1"), Context::probe_run),
            self.migration(self.migration_named("m2"), Context::probe_fail),
            self.migration(self.migration_named("m3"), Context::probe_run),
        ];
        ensure!(self.migrations_apply(&failing).is_err(), "a failing migration fails the plan");
        ensure!(
            self.migration_context().probe_runs() == 1,
            "the failed migration rolls back and later ones do not run"
        );
        let fixed = [
            self.migration(self.migration_named("m1"), Context::probe_run),
            self.migration(self.migration_named("m2"), Context::probe_run),
            self.migration(self.migration_named("m3"), Context::probe_run),
        ];
        let report = self.migrations_apply(&fixed).map_err(|e| anyhow!("the store refused: {e:?}"))?;
        ensure!(
            outcomes(&report, MigrationOutcome::AlreadyApplied) == self.migration_ids(&fixed[..1]),
            "the earlier completion is kept"
        );
        ensure!(
            outcomes(&report, MigrationOutcome::Applied) == self.migration_ids(&fixed[1..]),
            "the failed migration is retried"
        );
        ensure!(self.migration_context().probe_runs() == 3, "each migration commits once");
        Ok(())
    }

    /// Runs a baseline on a fresh database; its record then outranks later evidence.
    fn fresh_baseline_runs(&mut self) -> Result<()> {
        let plan = [
            self.migration_baseline(self.migration_named("m1"), Context::probe_run, |_| Ok(BaselineState::Fresh)),
            self.migration(self.migration_named("m2"), Context::probe_run),
        ];
        let report = self.migrations_apply(&plan).map_err(|e| anyhow!("the store refused: {e:?}"))?;
        ensure!(
            outcomes(&report, MigrationOutcome::Applied) == self.migration_ids(&plan)
                && outcomes(&report, MigrationOutcome::AdoptedBaseline).is_empty(),
            "a fresh baseline runs"
        );
        let replay = [
            self.migration_baseline(self.migration_named("m1"), Context::probe_run, |_| {
                Ok(BaselineState::Incompatible)
            }),
            self.migration(self.migration_named("m2"), Context::probe_run),
        ];
        let report = self.migrations_apply(&replay).map_err(|e| anyhow!("the store refused: {e:?}"))?;
        ensure!(
            outcomes(&report, MigrationOutcome::AlreadyApplied) == self.migration_ids(&replay),
            "a recorded baseline is not observed again"
        );
        ensure!(self.migration_context().probe_runs() == 2, "nothing reruns");
        Ok(())
    }

    /// Adopts a matching baseline without running it, then runs the following migrations.
    fn matching_baseline_adopts(&mut self) -> Result<()> {
        let plan = [
            self.migration_baseline(self.migration_named("m1"), Context::probe_run, |_| Ok(BaselineState::Matches)),
            self.migration(self.migration_named("m2"), Context::probe_run),
        ];
        let report = self.migrations_apply(&plan).map_err(|e| anyhow!("the store refused: {e:?}"))?;
        ensure!(
            outcomes(&report, MigrationOutcome::AdoptedBaseline) == self.migration_ids(&plan[..1]),
            "a matching baseline is adopted"
        );
        ensure!(
            outcomes(&report, MigrationOutcome::Applied) == self.migration_ids(&plan[1..]),
            "migrations after the baseline run"
        );
        ensure!(self.migration_context().probe_runs() == 1, "an adopted baseline never runs");
        Ok(())
    }

    /// Refuses an incompatible database without recording or running anything.
    fn incompatible_baseline_refuses(&mut self) -> Result<()> {
        let plan = [
            self.migration_baseline(self.migration_named("m1"), Context::probe_run, |_| {
                Ok(BaselineState::Incompatible)
            }),
            self.migration(self.migration_named("m2"), Context::probe_run),
        ];
        ensure!(self.migrations_apply(&plan).is_err(), "an incompatible database is refused");
        ensure!(self.migration_context().probe_runs() == 0, "a refused baseline runs nothing after it");
        let plan =
            [self.migration_baseline(self.migration_named("m1"), Context::probe_run, |_| Ok(BaselineState::Matches))];
        let report = self.migrations_apply(&plan).map_err(|e| anyhow!("the store refused: {e:?}"))?;
        ensure!(outcomes(&report, MigrationOutcome::AdoptedBaseline).len() == 1, "a refused baseline records nothing");
        Ok(())
    }
}

/// Lists the identities of a report's migrations that had the outcome, in plan order.
fn outcomes<Id: Clone>(report: &[(Id, MigrationOutcome)], outcome: MigrationOutcome) -> Vec<Id> {
    report.iter().filter(|(_, had)| *had == outcome).map(|(id, _)| id.clone()).collect()
}
