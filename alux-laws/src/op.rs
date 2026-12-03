//! One law as an operation: what checking it on a subject and an input means.

use crate::Failure;
use core::fmt::Debug;

/// Checks one law on a subject and an input.
///
/// A law reads its name and documentation from `OperationAlg`; this trait says only how it is
/// applied. Unlike `ApplyAlg` it is sync and borrows its subject, so a law runs on any subject,
/// `Send` or not. A `&self` law is handed `&*subject` by its generated `check`.
pub trait LawOp<S> {
    /// What the law takes beside its subject; `()` for a law over the subject alone.
    type Input;

    /// Checks the law on `subject` and `input`: [`Given::Holds`] when it held, [`Given::Vacuous`]
    /// when its precondition left the input out.
    ///
    /// # Errors
    ///
    /// Returns the [`Failure`] the law reports when it does not hold.
    fn check(&self, subject: &mut S, input: &Self::Input) -> Result<Given, Failure>;
}

/// What a law that held says of its input: it applied, or its precondition left the input out.
///
/// A law with a precondition returns `Given` or `Result<Given, E>` and states the precondition
/// with [`given!`](crate::given) in its body, so the precondition is part of the law and no
/// reader can skip it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Given {
    /// The precondition held and so did the law.
    Holds,
    /// The precondition left the input out: the law said nothing about it.
    Vacuous,
}

/// What a law method may return: `()`, `Given`, or `Result` of either with `E: Debug`.
pub trait IntoLawOutcome {
    /// Returns the outcome as a law states it.
    ///
    /// # Errors
    ///
    /// Returns a [`Failure`] when the law reported one.
    fn into_law_outcome(self) -> Result<Given, Failure>;
}

/// What a law with a precondition returns, so [`given!`](crate::given) can return early with it.
pub trait VacuousOutcome {
    /// Returns the outcome of a law whose precondition left its input out.
    fn vacuous() -> Self;
}

/// Returns early from a law with [`Given::Vacuous`] when `cond` is false.
///
/// The law returns `Given` or `Result<Given, E>`, and ends with `Given::Holds` (or
/// `Ok(Given::Holds)`) once it held.
///
/// ```
/// use alux_laws::{Given, given};
///
/// fn halving_doubles_back(n: &u32) -> Result<Given, String> {
///     given!(n.is_multiple_of(2));
///     if n / 2 * 2 != *n {
///         return Err(format!("{n} halved and doubled is not {n}"));
///     }
///     Ok(Given::Holds)
/// }
///
/// assert_eq!(halving_doubles_back(&4), Ok(Given::Holds));
/// assert_eq!(halving_doubles_back(&3), Ok(Given::Vacuous));
/// ```
#[macro_export]
macro_rules! given {
    ($cond:expr $(,)?) => {
        if !($cond) {
            return $crate::VacuousOutcome::vacuous();
        }
    };
}

impl IntoLawOutcome for () {
    fn into_law_outcome(self) -> Result<Given, Failure> {
        Ok(Given::Holds)
    }
}

impl IntoLawOutcome for Given {
    fn into_law_outcome(self) -> Result<Given, Failure> {
        Ok(self)
    }
}

impl<E: Debug> IntoLawOutcome for Result<(), E> {
    fn into_law_outcome(self) -> Result<Given, Failure> {
        self.map(|()| Given::Holds).map_err(|e| Failure::new(format!("{e:?}")))
    }
}

impl<E: Debug> IntoLawOutcome for Result<Given, E> {
    fn into_law_outcome(self) -> Result<Given, Failure> {
        self.map_err(|e| Failure::new(format!("{e:?}")))
    }
}

impl VacuousOutcome for Given {
    fn vacuous() -> Self {
        Given::Vacuous
    }
}

impl<E> VacuousOutcome for Result<Given, E> {
    fn vacuous() -> Self {
        Ok(Given::Vacuous)
    }
}
