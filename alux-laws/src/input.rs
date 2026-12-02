//! A law's condition on its input, stated by the input's type.
//!
//! A rule is a marker type that implements [`Check`] for the values it judges. [`Checked<T, C>`]
//! is a `T` that passed rule `C`. Its value is private, so the only way to one is
//! [`Checked::new`] or [`Checked::try_new`], which run the rule. A law that needs two different
//! keys takes `&Distinct<[K; 2]>`: the rule is written once, every pinned list, strategy and
//! hand-written input goes through it, and the law never checks it again.
//!
//! The rule is checked when the value is built, and holds after because a rule judges only the
//! value: what shared access cannot change and what `Clone` keeps (see [`Check`]).
//!
//! The rule is a named type rather than a closure, so it is part of the input's type: two suites
//! with different rules over the same values take different input types, and a runner that finds
//! inputs by type never feeds one the other's inputs.
//!
//! What a rule needs of the value (`PartialEq`, a trait of the domain) is stated where the rule
//! implements [`Check`]. A suite that takes a `Checked` input states no bound for it.

use core::fmt::{self, Debug};
use core::marker::PhantomData;
use core::ops::Deref;

/// A rule on values of `T`, implemented by a marker type that names it.
///
/// [`Checked`] runs the rule once, when the value is built, and never again: a law reads its
/// input, a `Clone` of a `Checked` clones the value without asking the rule, and `Copy` cannot
/// ask it. So a rule must judge only the value itself:
///
/// - what cannot change through `&`: `holds` reads no `Cell`, `RefCell`, atomic or other
///   interior mutability, since `Distinct::new([Cell::new(1), Cell::new(2)])` could be made
///   non-distinct through a shared borrow;
/// - what `Clone` keeps: `holds` reads no capacity, address or other detail a clone may drop,
///   since a rule asking a `Vec` for spare capacity passes the original and fails its clone.
///
/// A rule that reads only what `PartialEq` compares meets both.
///
/// ```
/// use alux_laws::{Check, Checked};
///
/// /// The rule of a pair that adds up to ten.
/// struct AddsToTen;
///
/// impl Check<(u8, u8)> for AddsToTen {
///     const WHY: &'static str = "the pair must add up to ten";
///
///     fn holds((a, b): &(u8, u8)) -> bool {
///         a + b == 10
///     }
/// }
///
/// let pair: Checked<_, AddsToTen> = Checked::new((3, 7));
/// let (a, b) = pair.get();
/// assert_eq!(a + b, 10);
/// ```
pub trait Check<T: ?Sized> {
    /// States what the rule asks, said with "must": "the values must all differ". A refused value
    /// panics with it.
    const WHY: &'static str;

    /// Reports whether `value` passes the rule.
    fn holds(value: &T) -> bool;
}

/// A `T` that passed rule `C`.
///
/// The struct states no bound, so a law, a struct or a fn can name a `Checked` input without
/// asking anything of `T` or `C`. Only building one asks `C: Check<T>`.
pub struct Checked<T, C>(T, PhantomData<fn() -> C>);

impl<T, C> Checked<T, C> {
    /// Borrows the value, to read or destructure: `let [a, b] = at.get();`.
    pub fn get(&self) -> &T {
        &self.0
    }

    /// Returns the value, owned.
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T, C: Check<T>> Checked<T, C> {
    /// Returns `value` as one that passed the rule.
    ///
    /// ```
    /// use alux_laws::Distinct;
    ///
    /// let keys = Distinct::new([b"key".to_vec(), b"other".to_vec()]);
    /// assert_eq!(keys[1], b"other");
    /// ```
    ///
    /// # Panics
    ///
    /// Panics with `bad law input: ` and the rule's [`WHY`](Check::WHY) when `value` does not
    /// pass, located at the caller's line. The message does not show the value, so `T` need not
    /// be `Debug`.
    ///
    /// ```should_panic
    /// use alux_laws::Distinct;
    ///
    /// let _ = Distinct::new([1, 2, 1]); // bad law input: the values must all differ
    /// ```
    #[track_caller]
    pub fn new(value: T) -> Self {
        assert!(C::holds(&value), "bad law input: {}", C::WHY);
        Checked(value, PhantomData)
    }

    /// Returns `value` as one that passed the rule, or `None` when it does not: what a strategy
    /// filters its draws with.
    ///
    /// ```
    /// use alux_laws::Ascending;
    ///
    /// let draws = [[1, 2, 3], [2, 2, 3], [3, 1, 2]];
    /// let kept: Vec<_> = draws.into_iter().filter_map(Ascending::try_new).collect();
    /// assert_eq!(kept, [Ascending::new([1, 2, 3])]);
    /// ```
    pub fn try_new(value: T) -> Option<Self> {
        C::holds(&value).then_some(Checked(value, PhantomData))
    }
}

impl<T, C> Deref for Checked<T, C> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

/// Shows the value alone: a report prints the input, not its wrapper.
impl<T: Debug, C> Debug for Checked<T, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl<T: Clone, C> Clone for Checked<T, C> {
    fn clone(&self) -> Self {
        Checked(self.0.clone(), PhantomData)
    }
}

impl<T: Copy, C> Copy for Checked<T, C> {}

impl<T: PartialEq, C> PartialEq for Checked<T, C> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T: Eq, C> Eq for Checked<T, C> {}

/// The rule of [`Distinct`]: the values all differ from each other.
#[derive(Debug, Clone, Copy)]
pub struct AllDiffer;

impl<T: PartialEq, const N: usize> Check<[T; N]> for AllDiffer {
    const WHY: &'static str = "the values must all differ";

    fn holds(values: &[T; N]) -> bool {
        values.iter().enumerate().all(|(i, value)| !values[..i].contains(value))
    }
}

/// The rule of [`Ascending`]: each value is below the next.
#[derive(Debug, Clone, Copy)]
pub struct StrictlyAscending;

impl<T: PartialOrd, const N: usize> Check<[T; N]> for StrictlyAscending {
    const WHY: &'static str = "each value must be below the next";

    fn holds(values: &[T; N]) -> bool {
        values.windows(2).all(|pair| pair[0] < pair[1])
    }
}

/// The rule of [`VecOfAtLeast`]: the list has at least `N` items.
#[derive(Debug, Clone, Copy)]
pub struct AtLeast<const N: usize>;

/// The rule of [`NonEmpty`]: the list has an item.
pub type HasAnItem = AtLeast<1>;

impl<T, const N: usize> Check<Vec<T>> for AtLeast<N> {
    const WHY: &'static str = if N == 1 { "the list must have an item" } else { AtLeastWhy::<N>::WHY };

    fn holds(values: &Vec<T>) -> bool {
        values.len() >= N
    }
}

/// Spells "the list must have at least `N` items" at compile time, so each `AtLeast<N>` has one
/// `WHY` that names its own `N`.
struct AtLeastWhy<const N: usize>;

impl<const N: usize> AtLeastWhy<N> {
    const SPELLED: &'static ([u8; 64], usize) = &spell_at_least(N);
    const WHY: &'static str = match core::str::from_utf8(Self::SPELLED.0.split_at(Self::SPELLED.1).0) {
        Ok(why) => why,
        Err(_) => panic!("the spelled rule is ASCII"),
    };
}

/// Returns the bytes of "the list must have at least `n` items" in a buffer, and their length.
const fn spell_at_least(n: usize) -> ([u8; 64], usize) {
    const HEAD: &[u8] = b"the list must have at least ";
    const TAIL: &[u8] = b" items";
    let mut out = [0u8; 64];
    let mut len = 0;
    let mut i = 0;
    while i < HEAD.len() {
        out[len] = HEAD[i];
        len += 1;
        i += 1;
    }
    let mut digits = [0u8; 20];
    let mut count = 0;
    let mut rest = n;
    loop {
        digits[count] = b"0123456789"[rest % 10];
        count += 1;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    while count > 0 {
        count -= 1;
        out[len] = digits[count];
        len += 1;
    }
    i = 0;
    while i < TAIL.len() {
        out[len] = TAIL[i];
        len += 1;
        i += 1;
    }
    (out, len)
}

/// Values that all differ from each other: `Distinct<[K; 2]>`.
pub type Distinct<T> = Checked<T, AllDiffer>;

/// Values in strictly increasing order: `Ascending<[K; 3]>`.
pub type Ascending<T> = Checked<T, StrictlyAscending>;

/// A list with at least one item: `NonEmpty<Vec<T>>`, the same type as `VecOfAtLeast<T, 1>`.
pub type NonEmpty<T> = Checked<T, HasAnItem>;

/// A list of at least `N` items: `VecOfAtLeast<T, 2>`.
pub type VecOfAtLeast<T, const N: usize> = Checked<Vec<T>, AtLeast<N>>;

#[cfg(test)]
mod tests {
    use core::cell::RefCell;
    use std::panic;

    use super::{Ascending, Check, Checked, Distinct, NonEmpty, VecOfAtLeast};

    /// A rule of a domain: the pair adds up to ten.
    struct AddsToTen;

    impl Check<(u8, u8)> for AddsToTen {
        const WHY: &'static str = "the pair must add up to ten";

        fn holds((a, b): &(u8, u8)) -> bool {
            a + b == 10
        }
    }

    /// A value that has no trait at all, not even `Debug`.
    struct Bare(u8);

    /// A rule over a bare value: it is small.
    struct Small;

    impl Check<Bare> for Small {
        const WHY: &'static str = "the value must be below ten";

        fn holds(Bare(value): &Bare) -> bool {
            *value < 10
        }
    }

    /// Names a `Checked` with no bound on its value or rule.
    struct Holder<T, C> {
        at: Checked<T, C>,
    }

    /// Holds a `Checked` with no bound on its value or rule.
    fn hold<T, C>(at: Checked<T, C>) -> Holder<T, C> {
        Holder { at }
    }

    /// Reads a `Checked` with no bound on its value or rule, as a law does.
    fn first<T, C>(at: &Checked<[T; 2], C>) -> &T {
        &at.get()[0]
    }

    thread_local! {
        static PANICKED_AT: RefCell<Option<(String, u32)>> = const { RefCell::new(None) };
    }

    /// Returns where `refuse` panicked, as `(file, line)`.
    fn panic_location(refuse: impl FnOnce() + panic::UnwindSafe) -> Option<(String, u32)> {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(|info| {
            let at = info.location().map(|at| (at.file().to_owned(), at.line()));
            PANICKED_AT.with(|cell| *cell.borrow_mut() = at);
        }));
        let refused = panic::catch_unwind(refuse);
        panic::set_hook(previous);
        assert!(refused.is_err(), "the value was not refused");
        PANICKED_AT.with(RefCell::take)
    }

    #[test]
    fn a_checked_value_shows_and_reads_as_its_value() {
        let pair = Distinct::new([1, 2]);
        let [a, b] = pair.get();
        assert_eq!((format!("{pair:?}"), *a, *b, pair[1]), ("[1, 2]".to_owned(), 1, 2, 2));
    }

    #[test]
    fn each_shared_shape_accepts_what_passes() {
        assert_eq!(Distinct::new([3, 1, 2]).into_inner(), [3, 1, 2]);
        assert_eq!(Ascending::new([1, 2, 3]).into_inner(), [1, 2, 3]);
        assert_eq!(NonEmpty::new(vec![0]).into_inner(), [0]);
        assert_eq!(VecOfAtLeast::<_, 3>::new(vec![1, 2, 3]).into_inner(), [1, 2, 3]);
    }

    #[test]
    #[should_panic(expected = "bad law input: the values must all differ")]
    fn equal_values_are_not_distinct() {
        let _ = Distinct::new([7, 8, 7]);
    }

    #[test]
    #[should_panic(expected = "bad law input: each value must be below the next")]
    fn a_repeat_is_not_ascending() {
        let _ = Ascending::new([1, 2, 2]);
    }

    #[test]
    #[should_panic(expected = "bad law input: the list must have an item")]
    fn an_empty_list_is_refused() {
        let _ = NonEmpty::new(Vec::<u8>::new());
    }

    #[test]
    #[should_panic(expected = "bad law input: the list must have at least 12 items")]
    fn a_short_list_is_refused_with_its_least_count() {
        let _ = VecOfAtLeast::<_, 12>::new(vec![0u8; 11]);
    }

    #[test]
    #[should_panic(expected = "bad law input: the pair must add up to ten")]
    fn a_rule_of_a_domain_refuses_with_its_own_reason() {
        let _: Checked<_, AddsToTen> = Checked::new((4, 5));
    }

    #[test]
    fn non_empty_is_at_least_one() {
        let one: VecOfAtLeast<u8, 1> = NonEmpty::new(vec![5]);
        assert_eq!(one.into_inner(), [5]);
    }

    #[test]
    fn try_new_keeps_what_passes_and_drops_the_rest() {
        assert!(Distinct::try_new([1, 1]).is_none() && Ascending::try_new([2, 1]).is_none());
        assert!(NonEmpty::try_new(Vec::<u8>::new()).is_none() && VecOfAtLeast::<_, 2>::try_new(vec![1]).is_none());
        assert!(Distinct::try_new([1, 2]).is_some() && VecOfAtLeast::<_, 2>::try_new(vec![1, 1]).is_some());
        assert_eq!(Checked::<_, AddsToTen>::try_new((4, 6)).map(Checked::into_inner), Some((4, 6)));
    }

    #[test]
    fn a_refusal_points_at_the_line_that_built_the_value() {
        let line = line!() + 2;
        let at = panic_location(|| {
            let _ = Distinct::new([1, 1]);
        });
        assert_eq!(at, Some((file!().to_owned(), line)));
    }

    #[test]
    fn the_checked_struct_asks_nothing_of_its_value_or_rule() {
        let holder = hold(Checked::<_, Small>::new(Bare(4)));
        let pair = hold(Distinct::new([1, 2]));
        assert_eq!((holder.at.get().0, *first(&pair.at)), (4, 1));
    }
}
