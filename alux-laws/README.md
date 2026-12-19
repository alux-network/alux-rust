# alux-laws

`alux-laws` states laws as a first-order program: a suite is a typed list of named operations, and interpreters read it.

A suite is an extension over the trait whose meaning it states, written `#[ext(name = XLaws, defunc(via = laws))]`. Each method is a law. The [`laws`] backend lowers it to an operation `Op_<law>` that states its name and documentation through `OperationAlg` and how it is checked through [`LawOp`], and to the suite's law program `Program_x_laws`, returned by `x_laws()`. The program is tagless-final, as an HTTP or JSON-RPC program is: it folds each law, in block order, through the interpreter's [`LawAlg::finish_law`], and its laws through [`LawsAlg`].

A suite states only laws. A law that takes an input holds for every input; which subject it runs on, which inputs it gets, pinned or sampled, and how many belong to the run. Every reader is an interpreter of the same program: the checker in `alux-laws-check` runs the laws, [`Names`] lists them, and [`Definitions`] reads what each one is, with nothing run.

```text
x_laws()                         the suite's law program, Program_x_laws
x_laws::<This, …, N>()           its type and const parameters, in the order the block declares them
a.join(b)                        primitive suites over one subject, checked together
suite.over(|root: &R| -> S)      the suite over a root R, its subject projected from it
```

```rust
use alux_ext::ext;
use alux_laws::{LawDefinitionsExt, LawNamesExt, laws};

pub trait CounterAlg {
    fn bump(&mut self);
    fn count(&self) -> u32;
}

#[ext(name = CounterLaws, defunc(via = laws))]
pub impl<This> This
where
    This: CounterAlg,
{
    /// Bumping adds one.
    fn bump_adds_one(&mut self) {
        let before = self.count();
        self.bump();
        assert_eq!(self.count(), before + 1);
    }

    /// Bumping a counter `steps` times adds `steps`.
    fn bumps_add_up(&mut self, steps: &u32) {
        let before = self.count();
        (0..*steps).for_each(|_| self.bump());
        assert_eq!(self.count(), before + steps);
    }
}

struct Counter(u32);

impl CounterAlg for Counter {
    fn bump(&mut self) {
        self.0 += 1;
    }

    fn count(&self) -> u32 {
        self.0
    }
}

let names = counter_laws::<Counter>().names();
assert_eq!(names, [("CounterLaws", "bump_adds_one"), ("CounterLaws", "bumps_add_up")]);

let definitions = counter_laws::<Counter>().definitions();
assert_eq!(definitions[1].doc, "Bumping a counter `steps` times adds `steps`.");
assert_eq!(definitions[1].input, "u32");
```

A run keeps each input once and lends it to every law that takes its type, on every subject, so a law borrows its input: `&Input`. A law over a sequence may take `impl Iterator<Item = &T>` or `impl IntoIterator<Item = &T>` instead, alone or as a part of a tuple whose other parts are such iterators or `&Input`. The run keeps a `Vec<T>` in its place, finds it by that type, and lends the law an iterator over it, so the law asks nothing of `T`, not even `Clone`. The iterator may be stated as `ExactSizeIterator` or `DoubleEndedIterator` as well, and one that adds `+ Clone` can be walked again. Items are never passed by value, since one kept list serves every law, and a law takes no type parameter of its own, since a run finds an input by its type.

```rust
use alux_ext::ext;
use alux_laws::{LawDefinitionsExt, laws};

pub trait Tally {
    fn add(&mut self, n: u32);
    fn total(&self) -> u32;
}

#[ext(name = TallyLaws, defunc(via = laws))]
pub impl<This> This
where
    This: Tally,
{
    /// Adding `a` then `b` adds what both hold.
    fn runs_add_up(&mut self, (a, b): (impl Iterator<Item = &u32> + Clone, impl Iterator<Item = &u32> + Clone)) {
        let before = self.total();
        let both: u32 = a.clone().chain(b.clone()).sum();
        a.chain(b).for_each(|n| self.add(*n));
        assert_eq!(self.total(), before + both);
    }
}

struct Sum(u32);

impl Tally for Sum {
    fn add(&mut self, n: u32) {
        self.0 += n;
    }

    fn total(&self) -> u32 {
        self.0
    }
}

assert_eq!(tally_laws::<Sum>().definitions()[0].input, "(alloc::vec::Vec<u32>, alloc::vec::Vec<u32>)");
```

A law that holds only for some inputs states its precondition in its body with [`given!`], and returns [`Given`] or `Result<Given, E>`. When the precondition is false the law returns [`Given::Vacuous`], so it says nothing about that input. The precondition is part of the law, so every reader that runs it runs the precondition too. A checker counts vacuous checks in [`Verdict::vacuous`] and fails a law that applied to no input. A checker that draws inputs draws again in place of a vacuous one, so the precondition is written once, in the law, and never repeated as a filter on what is drawn.

```rust
use alux_ext::ext;
use alux_laws::{Given, given, laws};

pub trait Store<K> {
    fn put(&mut self, key: K, value: u32);
    fn get(&self, key: &K) -> Option<u32>;
}

#[ext(name = StoreKeyLaws, defunc(via = laws))]
pub impl<This, K> This
where
    This: Store<K>,
    K: Clone + PartialEq,
{
    /// A value put under one key leaves another key's value as it was.
    fn keys_are_apart(&mut self, (key, other): &(K, K)) -> Result<Given, String> {
        given!(key != other);
        let before = self.get(other);
        self.put(key.clone(), 5);
        if self.get(other) != before {
            return Err("a put under one key changed another".into());
        }
        Ok(Given::Holds)
    }
}

struct Pairs(Vec<(u8, u32)>);

impl Store<u8> for Pairs {
    fn put(&mut self, key: u8, value: u32) {
        self.0.push((key, value));
    }

    fn get(&self, key: &u8) -> Option<u32> {
        self.0.iter().rev().find(|(k, _)| k == key).map(|(_, v)| *v)
    }
}

let mut store = Pairs(vec![(2, 9)]);
assert_eq!(store.keys_are_apart(&(1, 2)), Ok(Given::Holds));
assert_eq!(store.keys_are_apart(&(1, 1)), Ok(Given::Vacuous));
```
