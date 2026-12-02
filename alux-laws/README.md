# alux-laws

`alux-laws` states laws as a first-order program: a suite is a typed list of named operations, and interpreters read it.

A suite is an extension over the trait whose meaning it states, written `#[ext(name = XLaws, defunc(via = laws))]`. Each method is a law. The [`laws`] backend lowers it to an operation `Op_<law>` that states its name and documentation through `OperationAlg` and how it is checked through [`LawOp`], and to the suite's law program `Program_x_laws`, returned by `x_laws()`. The program is tagless-final, as an HTTP or JSON-RPC program is: it folds each law, in block order, through the interpreter's [`LawAlg::finish_law`], and its laws through [`LawsAlg`].

A suite states only laws. A law that takes an input holds for every input; which subject it runs on, which inputs it gets, pinned or sampled, and how many belong to the run. Every reader is an interpreter of the same program: the checker in `alux-laws-check` runs the laws, [`Names`] lists them, and [`Definitions`] reads what each one is, with nothing run.

```text
x_laws()                         the suite's law program, Program_x_laws
a.join(b)                        primitive suites over one subject, checked together
suite.over(|root: &R| -> S)      the suite over a root R, its subject projected from it
```

A law's condition on its input is stated by the input's type. [`Checked<T, C>`] is a `T` that passed the rule `C`, a marker type that implements [`Check`]. Its value is private and only [`Checked::new`] (which panics at the caller's line with the rule's `WHY`) or [`Checked::try_new`] (which a strategy filters its draws with) builds one, so every pinned list, strategy and hand-written input is checked once, where it is built, and the law reads it unchecked. That holds because a rule judges only the value: what cannot change through `&` (no `Cell` or other interior mutability in what it reads) and what `Clone` keeps (not a `Vec`'s capacity). The rule is named in the law's signature, and its bounds go on its `impl Check`, never on the suite. Four shapes are shared:

```text
Distinct<[T; N]>        values that all differ        AllDiffer
Ascending<[T; N]>       values below the next one     StrictlyAscending
NonEmpty<Vec<T>>        a list with an item           HasAnItem = AtLeast<1>
VecOfAtLeast<T, N>      a list of at least N items    AtLeast<N>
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

A law that needs two different keys takes them as `Distinct<[K; 2]>`, and its suite asks nothing of `K` for it:

```rust
use alux_ext::ext;
use alux_laws::{Distinct, LawDefinitionsExt, laws};

pub trait Store<K> {
    fn put(&mut self, key: K, value: u32);
    fn get(&self, key: &K) -> Option<u32>;
}

#[ext(name = StoreKeyLaws, defunc(via = laws))]
pub impl<This, K> This
where
    This: Store<K>,
    K: Clone,
{
    /// A value put under one key leaves another key's value as it was.
    fn keys_are_apart(&mut self, keys: &Distinct<[K; 2]>) {
        let [key, other] = keys.get();
        let before = self.get(other);
        self.put(key.clone(), 5);
        assert_eq!(self.get(other), before);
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
store.keys_are_apart(&Distinct::new([1, 2]));
assert_eq!(Distinct::try_new([3, 3]), None);
assert!(store_key_laws::<Pairs, u8>().definitions()[0].input.contains("AllDiffer"));
```
