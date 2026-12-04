//! Holds the SQLite migrator to every law `aluxdb-migration` states, and to its ledger, baselines and locking.

mod context;

use alux_laws_check::SubjectLawsExt as _;
use aluxdb_migration::{BaselineState, MigrationOutcome, MigrationSyntaxAlg, MigrationsExt as _, migration_laws};
use aluxdb_migration_sqlite::SqliteMigrator;
use aluxdb_query::StoreTransactionAlg;
use aluxdb_query::{FilterAlg, QueryExt as _, Table};
use anyhow::{Result, bail, ensure};
use context::{ITEMS, TestContext};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;

type Step = fn(&mut TestContext) -> Result<()>;

const PLAN: [(&str, Step); 2] = [("test/001_schema", TestContext::schema), ("test/002_data", TestContext::seed)];

fn migrate(context: &mut TestContext, steps: &[(&'static str, Step)]) -> Result<usize> {
    let mut migrator = SqliteMigrator::new(context)?;
    let plan: Vec<_> = steps.iter().map(|&(id, step)| migrator.migration(migrator.migration_named(id), step)).collect();
    let report = migrator.migrations_apply(&plan)?;
    Ok(report.iter().filter(|(_, outcome)| *outcome == MigrationOutcome::Applied).count())
}

#[test]
fn completions_survive_reopening_the_database() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("migrations.sqlite3");
    ensure!(migrate(&mut TestContext::open(&path)?, &PLAN)? == 2);
    let mut context = TestContext::open(&path)?;
    ensure!(migrate(&mut context, &PLAN)? == 0);
    ensure!(context.items() == 1);
    Ok(())
}

#[test]
fn failed_mixed_step_rolls_back_schema_and_nested_rows() -> Result<()> {
    let mut context = TestContext::in_memory()?;
    let failing: [(&str, Step); 1] = [("test/001_mixed", |context| {
        context.schema()?;
        context.seed_nested();
        bail!("data unavailable")
    })];
    ensure!(migrate(&mut context, &failing).is_err());
    ensure!(context.0.connection().is_autocommit());
    ensure!(context.0.table_columns(ITEMS.name[0]).is_empty());
    ensure!(context.0.count(Table { name: &["app_migrations"] }, context.0.filter_all()) == 0);
    Ok(())
}

#[test]
fn unwinding_step_rolls_back_and_keeps_the_connection_usable() -> Result<()> {
    let mut context = TestContext::in_memory()?;
    migrate(&mut context, &PLAN[..1])?;
    let panicking: [(&str, Step); 2] = [
        PLAN[0],
        ("test/002_data", |context| {
            context.seed()?;
            panic!("interrupted migration")
        }),
    ];
    ensure!(catch_unwind(AssertUnwindSafe(|| migrate(&mut context, &panicking))).is_err());
    ensure!(context.0.connection().is_autocommit());
    ensure!(context.items() == 0);
    ensure!(migrate(&mut context, &PLAN)? == 1);
    Ok(())
}

#[test]
fn baseline_evidence_is_observed_before_setup() -> Result<()> {
    let mut context = TestContext::in_memory()?;
    context.schema()?;
    let mut migrator = SqliteMigrator::new(&mut context)?;
    let baseline = [migrator.migration_baseline(
        migrator.migration_named("test/001_baseline"),
        |context| {
            context.schema()?;
            context.seed()
        },
        |context| {
            Ok(if context.0.table_columns(ITEMS.name[0]).is_empty() {
                BaselineState::Fresh
            } else {
                BaselineState::Matches
            })
        },
    )];
    let report = migrator.migrations_apply(&baseline)?;
    ensure!(report == [("test/001_baseline".to_owned(), MigrationOutcome::AdoptedBaseline)]);
    ensure!(context.items() == 0);
    Ok(())
}

#[test]
fn concurrent_startups_apply_each_migration_once() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("migrations.sqlite3");
    let barrier = Arc::new(Barrier::new(2));
    let threads: Vec<_> = (0..2)
        .map(|_| {
            let path = path.clone();
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || -> Result<usize> {
                let mut context = TestContext::open(&path)?;
                context.0.connection().busy_timeout(Duration::from_secs(5))?;
                barrier.wait();
                migrate(&mut context, &PLAN)
            })
        })
        .collect();
    let mut applied = 0;
    for thread in threads {
        applied += thread.join().expect("migration thread panicked")?;
    }
    ensure!(applied == 2);
    ensure!(TestContext::open(&path)?.items() == 1);
    Ok(())
}

#[test]
fn outer_transactions_are_rejected_before_changes() -> Result<()> {
    let mut context = TestContext::in_memory()?;
    ensure!(context.store_transaction(|context| migrate(context, &PLAN)).is_err());
    ensure!(context.0.table_columns(ITEMS.name[0]).is_empty());
    Ok(())
}

/// Makes a migrator over a fresh database. A migrator borrows its context, so the context of each
/// law is left to live as long as the test.
fn migrator() -> SqliteMigrator<'static, TestContext> {
    let context = Box::leak(Box::new(TestContext::in_memory().expect("an in-memory database")));
    SqliteMigrator::new(context).expect("a migrator")
}

#[test]
fn the_sqlite_migrator_obeys_the_migration_laws() {
    migrator.check().obeys(migration_laws());
}
