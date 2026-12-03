//! Composes the calls a program states into the module that makes them.

use crate::{RsArgument, RsSource};
use alux_http::{HttpMethod, HttpSelectorAlg, RouteAlg, RoutePath, SelectorAlg, describe_path};
use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq, Eq)]
enum RsSelectorPart {
    Method(HttpMethod),
    Path(RoutePath),
    Prefix(RoutePath),
}

/// Carries route-selection meaning, which a call reads as a method and a path template.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RsSelector {
    parts: Vec<RsSelectorPart>,
}

impl RsSelector {
    /// Returns the composed path template this selector matches.
    pub fn path(&self) -> String {
        describe_path(self.parts.iter().filter_map(|part| match part {
            RsSelectorPart::Path(path) | RsSelectorPart::Prefix(path) => Some(path),
            RsSelectorPart::Method(_) => None,
        }))
    }

    fn method(&self) -> Option<HttpMethod> {
        self.parts.iter().rev().find_map(|part| match part {
            RsSelectorPart::Method(method) => Some(*method),
            RsSelectorPart::Path(_) | RsSelectorPart::Prefix(_) => None,
        })
    }
}

/// One call, before the method and path it is made under are composed around it.
#[derive(Debug, Clone)]
pub struct RsCall {
    pub(crate) name: String,
    pub(crate) doc: &'static str,
    pub(crate) parameters: Vec<(String, RsArgument)>,
    pub(crate) answer: String,
}

impl RsCall {
    /// Writes what the operation was documented as, as the comment a caller reads.
    fn documented(&self) -> String {
        self.doc.trim().lines().map(|line| format!("/// {line}").trim_end().to_owned() + "\n").collect()
    }

    /// Writes the function stating this call under the method and path template.
    fn function(&self, method: HttpMethod, path: &str) -> String {
        let stated =
            self.parameters.iter().filter_map(|(name, argument)| Some((name, argument, argument.source.method()?)));
        let parameters = stated
            .clone()
            .map(|(name, argument, _)| {
                // A segment is text in a path; anything else is lent to the call as it is.
                let rust = if argument.source == RsSource::Path && argument.rust == "String" {
                    "&str".to_owned()
                } else {
                    format!("&{}", argument.rust)
                };
                format!("{name}: {rust}")
            })
            .collect::<Vec<_>>();
        let mut body = format!("aluxweb_httpcall_serde::Call::new(\"{}\", \"{path}\")", method.label());
        for (name, _, stating) in stated {
            let _ = write!(body, ".{stating}({name})");
        }
        format!(
            "{}pub fn {}({}) -> aluxweb_httpcall_serde::Call<{}> {{\n    {body}\n}}\n",
            self.documented(),
            self.name,
            parameters.join(", "),
            self.answer,
        )
    }
}

/// A client module: one function per call the program states, each returning the call as a value.
#[derive(Debug, Clone, Default)]
pub struct RsModule {
    functions: BTreeMap<String, String>,
    calls: Vec<(RsSelector, RsCall)>,
}

impl RsModule {
    /// Writes the module: the imports given, then every call in name order.
    pub fn render(&self, imports: &[&str]) -> String {
        let imports = imports.iter().fold(String::new(), |mut written, import| {
            let _ = writeln!(written, "use {import};");
            written
        });
        let functions = self.functions.values().map(String::as_str).collect::<Vec<_>>().join("\n");
        format!("{imports}\n{functions}")
    }

    /// Returns the name each call is written under, in name order.
    pub fn call_names(&self) -> Vec<&str> {
        self.functions.keys().map(String::as_str).collect()
    }

    /// Writes every call whose method and path are now composed; one composed without a method
    /// states nothing a caller could make, so it is left out.
    fn written(mut self) -> Self {
        self.functions = self
            .calls
            .iter()
            .filter_map(|(selector, call)| {
                Some((call.name.clone(), call.function(selector.method()?, &selector.path())))
            })
            .collect();
        self
    }
}

/// Composes route selection as the method and path a call is made under.
#[derive(Debug, Default)]
pub struct RsRouteImpl;

impl SelectorAlg for RsRouteImpl {
    type Selector = RsSelector;

    fn identity(&self) -> RsSelector {
        RsSelector::default()
    }

    fn compose(&self, mut first: RsSelector, second: RsSelector) -> RsSelector {
        first.parts.extend(second.parts);
        first
    }
}

impl RouteAlg for RsRouteImpl {
    type Route = RsModule;
    type Selector = RsSelector;
    type Endpoint = RsCall;

    fn initial(&self) -> RsModule {
        RsModule::default()
    }

    fn coproduct(&self, mut left: RsModule, right: RsModule) -> RsModule {
        left.calls.extend(right.calls);
        left.written()
    }

    fn precompose(&self, selector: RsSelector, mut route: RsModule) -> RsModule {
        for (composed, _) in &mut route.calls {
            *composed = self.compose(selector.clone(), core::mem::take(composed));
        }
        route.written()
    }

    fn lift(&self, call: RsCall) -> RsModule {
        RsModule { functions: BTreeMap::new(), calls: vec![(RsSelector::default(), call)] }.written()
    }
}

impl HttpSelectorAlg for RsRouteImpl {
    type Selector = RsSelector;

    fn http_method(&self, method: HttpMethod) -> RsSelector {
        RsSelector { parts: vec![RsSelectorPart::Method(method)] }
    }

    fn http_path(&self, path: &RoutePath) -> RsSelector {
        RsSelector { parts: vec![RsSelectorPart::Path(path.clone())] }
    }

    fn http_prefix(&self, prefix: &RoutePath) -> RsSelector {
        RsSelector { parts: vec![RsSelectorPart::Prefix(prefix.clone())] }
    }
}
