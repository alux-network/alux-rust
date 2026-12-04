# aluxdb-migration

A migration is an identified transition of a database, recorded once it commits. One ordered plan holds schema changes, data changes, and steps that combine both; they share the same identity, ordering, failure, and completion meaning.

- `MigrationSyntaxAlg` declares a plan as first-order terms: each migration is a permanent ID, a step over the interpreter's context, and for a squashed baseline, the evidence that classifies an existing database. Specs write steps and evidence as extension methods of the context and the plan as an extension over the syntax, so every interpreter reads the same plan.
- `ProvisionAlg` gives a context additive provisioning of schema and row-shape terms and the list of existing application tables, for baseline evidence.
- `MigrationAlg` applies one migration atomically with its completion record and states the outcome: `Applied`, `AdoptedBaseline`, or `AlreadyApplied`. A failed migration leaves neither changes nor a record and stays eligible for retry.
- IDs are written `namespace/name` (`MigrationSyntaxAlg::migration_named`), and `MigrationAlg::migration_same_namespace` tells whether two share a namespace. `MigrationAlg::migrations_recorded` lists every completion the database holds; a plan refuses to run, before any step, when its namespaces record a migration it does not declare, because a newer version migrated the database. Other namespaces sharing the database are ignored.
- A baseline's evidence returns `Fresh`, `Matches`, or `Incompatible`. A fresh database runs the baseline, a matching one records it without running it, and an incompatible one is refused.
- `MigrationPlanExt` rejects duplicate and unordered identities before anything runs. `MigrationsExt` applies a valid plan in order, stops at the first failure, keeps earlier completions, and answers each migration of the plan with its outcome, in plan order.
- [`migration_laws()`] states these obligations as laws, each over a fresh database whose context answers [`MigrationProbeAlg`]; `aluxdb-migration-memory` and `aluxdb-migration-sqlite` interpret them. The laws compile under the `laws` feature, which an interpreter enables in its `[dev-dependencies]`.

A spec states its steps as extensions of the context's capabilities and its plan as an extension over the syntax, so the plan names no interpreter:

```rust
use alux_ext::ext;
use aluxdb_migration::MigrationSyntaxAlg;

/// A counter a database keeps.
pub trait CounterAlg {
    /// Explains why the counter could not change.
    type Error;

    /// Adds to the counter.
    fn counter_add(&mut self, n: u32) -> Result<(), Self::Error>;
}

#[ext(name = CounterStepsExt)]
pub impl<This> This
where
    This: CounterAlg,
{
    /// Starts the counter at one.
    fn counter_start(&mut self) -> Result<(), This::Error> {
        self.counter_add(1)
    }

    /// Moves the counter on by ten.
    fn counter_jump(&mut self) -> Result<(), This::Error> {
        self.counter_add(10)
    }
}

#[ext(name = CounterPlanExt)]
pub impl<This, Context, Error> This
where
    This: MigrationSyntaxAlg<Context = Context, Error = Error>,
    Context: CounterAlg<Error = Error>,
{
    /// Declares the counter's migrations, in order.
    fn counter_plan(&self) -> Vec<This::Migration> {
        vec![
            self.migration(self.migration_named("counter/1-start"), Context::counter_start),
            self.migration(self.migration_named("counter/2-jump"), Context::counter_jump),
        ]
    }
}
```

Completion is a committed fact about an identified transition, never inferred from a schema version label. External effects (network, filesystem) are not covered by the atomic commit; store durable pending work with the migration's data and deliver it idempotently.
