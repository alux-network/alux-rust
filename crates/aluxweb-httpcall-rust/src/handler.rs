//! Reads one endpoint as the call a Rust caller writes.

use crate::{
    RsBodyInput, RsCall, RsCookieInput, RsHeaderInput, RsInputsAlg, RsModule, RsOutputAlg, RsPathInput, RsQueryInput,
    RsRouteImpl, RsSelector, RsUnstatedInput,
};
use alux_ext::{ApplyAlg, HandlerContextAlg, OperationAlg};
use alux_http::{
    HandlerAlg, HandlerEndpointAlg, HttpInputAlg, HttpMethod, HttpSelectorAlg, OutputKindAlg, RouteAlg, RoutePath,
    SelectorAlg,
};
use std::sync::Arc;

/// Interprets typed HTTP programs as a Rust client module.
///
/// Nothing is applied and no request is made. Each endpoint is read for what a caller states and
/// what they receive, which is the same program an executing interpretation answers.
#[derive(Debug, Clone, Copy, Default)]
pub struct RsHttpClient;

/// Names a type as Rust code that imports what it names writes it: every path reduced to its last
/// segment, so `alloc::vec::Vec<my_api::wire::UserView>` is `Vec<UserView>`.
pub fn rust_type<Type: ?Sized + 'static>() -> String {
    let full = std::any::type_name::<Type>();
    let mut named = String::new();
    let mut path = String::new();
    for character in full.chars() {
        if character.is_alphanumeric() || character == '_' || character == ':' {
            path.push(character);
        } else {
            named.push_str(path.rsplit("::").next().unwrap_or_default());
            path.clear();
            named.push(character);
        }
    }
    named.push_str(path.rsplit("::").next().unwrap_or_default());
    named
}

impl<Context> HandlerContextAlg<Context> for RsHttpClient
where
    Context: Send + Sync + 'static,
{
    // A client applies nothing, so the handle it names is only what the program's obligation asks
    // for: an owned reference to the domain the operations read.
    type Handle = Arc<Context>;
}

impl HandlerAlg for RsHttpClient {
    type Endpoint = RsCall;
}

impl HttpInputAlg for RsHttpClient {
    type Path<I> = RsPathInput<I>;
    type Query<I> = RsQueryInput<I>;
    type Body<I> = RsBodyInput<I>;
    // A form, parts, or a raw body are bodies a caller states; this client writes each as JSON.
    type Form<I> = RsBodyInput<I>;
    type Multipart<I> = RsBodyInput<I>;
    type RawBody<I> = RsBodyInput<I>;
    type Header<I> = RsHeaderInput<I>;
    type Cookie<I> = RsCookieInput<I>;
    // A caller states an authentication value in a header; an endpoint context it never states.
    type Auth<I> = RsHeaderInput<I>;
    type Context<I> = RsUnstatedInput<I>;
}

impl<Handle, Inputs, Args, Transform, Answering, Output> HandlerEndpointAlg<Handle, Inputs, Args, Transform, Output>
    for RsHttpClient
where
    Inputs: RsInputsAlg,
    Transform: OutputKindAlg<Self, Output, Transform = Answering>,
    Answering: RsOutputAlg<Output>,
{
    fn finish_handler<Handler>(&self, _handler: Handler) -> RsCall
    where
        Handler: OperationAlg + ApplyAlg<Handle, Args, Output = Output> + Send + Sync + 'static,
    {
        let names = Handler::ARG_NAMES.iter().map(|name| (*name).to_owned());
        RsCall {
            name: Handler::NAME.to_owned(),
            doc: Handler::DOC,
            parameters: names.zip(Inputs::describe()).collect(),
            answer: Answering::answer(),
        }
    }
}

impl SelectorAlg for RsHttpClient {
    type Selector = RsSelector;

    fn identity(&self) -> Self::Selector {
        SelectorAlg::identity(&RsRouteImpl)
    }

    fn compose(&self, first: Self::Selector, second: Self::Selector) -> Self::Selector {
        SelectorAlg::compose(&RsRouteImpl, first, second)
    }
}

impl RouteAlg for RsHttpClient {
    type Route = RsModule;
    type Selector = RsSelector;
    type Endpoint = RsCall;

    fn initial(&self) -> Self::Route {
        RouteAlg::initial(&RsRouteImpl)
    }

    fn coproduct(&self, left: Self::Route, right: Self::Route) -> Self::Route {
        RouteAlg::coproduct(&RsRouteImpl, left, right)
    }

    fn precompose(&self, selector: Self::Selector, route: Self::Route) -> Self::Route {
        RouteAlg::precompose(&RsRouteImpl, selector, route)
    }

    fn lift(&self, endpoint: Self::Endpoint) -> Self::Route {
        RouteAlg::lift(&RsRouteImpl, endpoint)
    }
}

impl HttpSelectorAlg for RsHttpClient {
    type Selector = RsSelector;

    fn http_method(&self, method: HttpMethod) -> Self::Selector {
        HttpSelectorAlg::http_method(&RsRouteImpl, method)
    }

    fn http_path(&self, path: &RoutePath) -> Self::Selector {
        HttpSelectorAlg::http_path(&RsRouteImpl, path)
    }

    fn http_prefix(&self, prefix: &RoutePath) -> Self::Selector {
        HttpSelectorAlg::http_prefix(&RsRouteImpl, prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::rust_type;

    #[test]
    fn a_type_is_named_as_code_importing_it_writes_it() {
        assert_eq!(rust_type::<Vec<Option<String>>>(), "Vec<Option<String>>");
        assert_eq!(rust_type::<(u8, std::collections::BTreeMap<String, i64>)>(), "(u8, BTreeMap<String, i64>)");
    }
}
