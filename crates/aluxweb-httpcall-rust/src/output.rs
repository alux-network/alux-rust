//! States what a call answers with, in the vocabulary a Rust caller writes.

use crate::{RsHttpClient, rust_type};
use alux_http::{
    BytesOutAlg, EmptyOutAlg, FileOutAlg, HeaderOutAlg, HeadersOutAlg, HtmlOutAlg, JsonOutAlg, OutputAlg,
    RedirectOutAlg, ResultOutAlg, StatusOutAlg, StreamOutAlg, TextOutAlg,
};
use core::marker::PhantomData;

/// States what one output kind answers a caller with.
///
/// A failure is the call's `Err` rather than a value, so what a call answers with is what it
/// answers with when it answers at all.
pub trait RsOutputAlg<From> {
    /// Reads the type a caller receives, as Rust names it.
    fn answer() -> String;
}

/// Answers with whatever the handler's result states.
pub struct RsJsonOutput;

impl<From> OutputAlg<From> for RsJsonOutput {
    type Output = From;

    fn output(from: From) -> From {
        from
    }
}

impl<From: 'static> RsOutputAlg<From> for RsJsonOutput {
    fn answer() -> String {
        rust_type::<From>()
    }
}

macro_rules! rs_outputs {
    ($($output:ident => $answer:literal, $meaning:literal),+ $(,)?) => {
        $(
            #[doc = concat!("Answers a caller with what ", $meaning, " states.")]
            pub struct $output;

            impl<From> OutputAlg<From> for $output {
                type Output = From;

                fn output(from: From) -> From {
                    from
                }
            }

            impl<From> RsOutputAlg<From> for $output {
                fn answer() -> String {
                    $answer.to_owned()
                }
            }
        )+
    };
}

rs_outputs! {
    RsTextOutput     => "String", "plain text",
    RsHtmlOutput     => "String", "HTML",
    RsRedirectOutput => "()", "a redirect",
    RsEmptyOutput    => "()", "an answer with no body",
    RsBytesOutput    => "Vec<u8>", "a raw-byte answer",
    RsFileOutput     => "Vec<u8>", "a file",
    RsStreamOutput   => "aluxweb_httpcall_serde::Streamed", "an answer produced over time",
}

/// Answers with what the kind beneath states, since a header reaches a caller beside it.
pub struct RsHeaderOutput<Inner, Name>(PhantomData<fn(Inner, Name)>);

impl<Inner, Name, From> OutputAlg<From> for RsHeaderOutput<Inner, Name> {
    type Output = From;

    fn output(from: From) -> From {
        from
    }
}

impl<Inner, Name, Value, Rest> RsOutputAlg<(Value, Rest)> for RsHeaderOutput<Inner, Name>
where
    Inner: RsOutputAlg<Rest>,
{
    fn answer() -> String {
        Inner::answer()
    }
}

impl HeaderOutAlg for RsHttpClient {
    type Header<Inner, Name> = RsHeaderOutput<Inner, Name>;
}

/// Answers with what the kind beneath states, since the headers a product states reach a caller
/// beside it.
pub struct RsHeadersOutput<Inner, Headers>(PhantomData<fn(Inner, Headers)>);

impl<Inner, Headers, From> OutputAlg<From> for RsHeadersOutput<Inner, Headers> {
    type Output = From;

    fn output(from: From) -> From {
        from
    }
}

impl<Inner, Headers, Rest> RsOutputAlg<(Headers, Rest)> for RsHeadersOutput<Inner, Headers>
where
    Inner: RsOutputAlg<Rest>,
{
    fn answer() -> String {
        Inner::answer()
    }
}

impl HeadersOutAlg for RsHttpClient {
    type Headers<Inner, Headers> = RsHeadersOutput<Inner, Headers>;
}

/// Answers with what the kind beneath states, whatever status the endpoint declared.
pub struct RsStatusOutput<Inner, const CODE: u16>(PhantomData<Inner>);

impl<Inner, From, const CODE: u16> OutputAlg<From> for RsStatusOutput<Inner, CODE> {
    type Output = From;

    fn output(from: From) -> From {
        from
    }
}

impl<Inner, From, const CODE: u16> RsOutputAlg<From> for RsStatusOutput<Inner, CODE>
where
    Inner: RsOutputAlg<From>,
{
    fn answer() -> String {
        Inner::answer()
    }
}

/// Answers with what the kind beneath states, since a failure is the call's `Err` instead.
pub struct RsResultOutput<Inner, Error>(PhantomData<fn(Inner, Error)>);

impl<Inner, Error, From> OutputAlg<From> for RsResultOutput<Inner, Error> {
    type Output = From;

    fn output(from: From) -> From {
        from
    }
}

impl<Inner, Error, Value> RsOutputAlg<Result<Value, Error>> for RsResultOutput<Inner, Error>
where
    Inner: RsOutputAlg<Value>,
{
    fn answer() -> String {
        Inner::answer()
    }
}

macro_rules! rs_kinds {
    ($($alg:ident => $selected:ident, $output:ty),+ $(,)?) => {
        $(
            impl $alg for RsHttpClient {
                type $selected<From> = $output;
            }
        )+
    };
}

rs_kinds! {
    JsonOutAlg     => Json, RsJsonOutput,
    FileOutAlg     => File, RsFileOutput,
    TextOutAlg     => Text, RsTextOutput,
    HtmlOutAlg     => Html, RsHtmlOutput,
    BytesOutAlg    => Bytes, RsBytesOutput,
    EmptyOutAlg    => Empty, RsEmptyOutput,
    RedirectOutAlg => Redirect, RsRedirectOutput,
    StreamOutAlg   => Stream, RsStreamOutput,
}

impl StatusOutAlg for RsHttpClient {
    type Status<Inner, const CODE: u16> = RsStatusOutput<Inner, CODE>;
}

impl ResultOutAlg for RsHttpClient {
    type Result<Inner, Error> = RsResultOutput<Inner, Error>;
}
