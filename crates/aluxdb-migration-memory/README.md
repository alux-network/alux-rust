# aluxdb-migration-memory

Two interpretations of `aluxdb-migration` plans besides SQLite:

- `ReferenceMigrator` applies a plan to a cloneable in-memory context with an in-memory ledger. It restores the context's snapshot when a step fails, so it states the meaning the conformance laws check with no database in the way.
- `MigrationListing` reads a plan without running it: each migration's ID and whether it is a baseline.

```rust
use alux_ext::ext;
use aluxdb_migration::{MigrationOutcome, MigrationSyntaxAlg, MigrationsExt as _};
use aluxdb_migration_memory::{MigrationEntry, MigrationListing, ReferenceMigrator};

pub trait CounterAlg {
    type Error;

    fn counter_add(&mut self, n: u32) -> Result<(), Self::Error>;
}

#[ext(name = CounterStepsExt)]
pub impl<This> This
where
    This: CounterAlg,
{
    fn counter_start(&mut self) -> Result<(), This::Error> {
        self.counter_add(1)
    }
}

#[ext(name = CounterPlanExt)]
pub impl<This, Context, Error> This
where
    This: MigrationSyntaxAlg<Context = Context, Error = Error>,
    Context: CounterAlg<Error = Error>,
{
    fn counter_plan(&self) -> Vec<This::Migration> {
        vec![self.migration(self.migration_named("counter/1-start"), Context::counter_start)]
    }
}

#[derive(Clone)]
struct Counter(u32);

impl CounterAlg for Counter {
    type Error = anyhow::Error;

    fn counter_add(&mut self, n: u32) -> anyhow::Result<()> {
        self.0 += n;
        Ok(())
    }
}

let listing = MigrationListing::<Counter, anyhow::Error>::new();
assert_eq!(listing.counter_plan(), [MigrationEntry { id: "counter/1-start", baseline: false }]);

let mut migrator = ReferenceMigrator::new(Counter(0));
let plan = migrator.counter_plan();
assert_eq!(migrator.migrations_apply(&plan)?, [("counter/1-start", MigrationOutcome::Applied)]);
assert_eq!(migrator.migrations_apply(&plan)?, [("counter/1-start", MigrationOutcome::AlreadyApplied)]);
assert_eq!(migrator.context.0, 1);
# Ok::<(), anyhow::Error>(())
```
