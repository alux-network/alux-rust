//! States where each argument comes from, in the vocabulary a Rust caller writes.

use crate::rust_type;
use core::marker::PhantomData;

/// Where a call says one argument goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RsSource {
    /// A segment the path binds.
    Path,
    /// Values in the query string.
    Query,
    /// Headers the caller sends.
    Header,
    /// Cookies the caller sends.
    Cookie,
    /// The request body, written as JSON.
    Body,
    /// Something a caller does not state.
    Unstated,
}

impl RsSource {
    /// Returns the method of `aluxweb_httpcall_serde::Call` that states an argument going here.
    pub fn method(self) -> Option<&'static str> {
        match self {
            Self::Path => Some("path"),
            Self::Query => Some("query"),
            Self::Header => Some("header"),
            Self::Cookie => Some("cookie"),
            Self::Body => Some("body"),
            Self::Unstated => None,
        }
    }
}

/// One argument, as a call takes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RsArgument {
    /// Where the argument goes.
    pub source: RsSource,
    /// The type the argument carries, as Rust names it.
    pub rust: String,
}

/// States how a call takes one argument.
pub trait RsInputAlg {
    /// Reads the type this argument carries, and where it goes.
    fn describe() -> RsArgument;
}

macro_rules! rs_inputs {
    ($($marker:ident => $source:expr, $meaning:literal),+ $(,)?) => {
        $(
            #[doc = concat!("Takes ", $meaning, ".")]
            pub struct $marker<Input>(PhantomData<Input>);

            impl<Input: 'static> RsInputAlg for $marker<Input> {
                fn describe() -> RsArgument {
                    RsArgument { source: $source, rust: rust_type::<Input>() }
                }
            }
        )+
    };
}

rs_inputs! {
    RsPathInput     => RsSource::Path, "a segment the path binds",
    RsQueryInput    => RsSource::Query, "values in the query string",
    RsHeaderInput   => RsSource::Header, "headers the caller sends",
    RsCookieInput   => RsSource::Cookie, "cookies the caller sends",
    RsBodyInput     => RsSource::Body, "a request body written as JSON",
    RsUnstatedInput => RsSource::Unstated, "nothing, because a caller states nothing here",
}

/// States the whole argument product a call takes, in declaration order.
pub trait RsInputsAlg {
    /// Reads each argument, in the order the declaration states them.
    fn describe() -> Vec<RsArgument>;
}

impl RsInputsAlg for () {
    fn describe() -> Vec<RsArgument> {
        Vec::new()
    }
}

macro_rules! rs_products {
    ($($input:ident),+ $(,)?) => {
        impl<$($input),+> RsInputsAlg for ($($input,)+)
        where
            $($input: RsInputAlg,)+
        {
            fn describe() -> Vec<RsArgument> {
                vec![$($input::describe(),)+]
            }
        }
    };
}

rs_products!(I1);
rs_products!(I1, I2);
rs_products!(I1, I2, I3);
rs_products!(I1, I2, I3, I4);
rs_products!(I1, I2, I3, I4, I5);
rs_products!(I1, I2, I3, I4, I5, I6);
rs_products!(I1, I2, I3, I4, I5, I6, I7);
rs_products!(I1, I2, I3, I4, I5, I6, I7, I8);
