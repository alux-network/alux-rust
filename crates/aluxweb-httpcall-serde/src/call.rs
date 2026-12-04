use aluxweb_encoding::PercentAlg as _;
use aluxweb_encoding_plain::Encoding;
use aluxweb_httpcall::AnswerAlg;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::fmt::Display;
use std::marker::PhantomData;

/// One call to an HTTP surface, as a value: its method, its path with every segment filled, the
/// headers and query it states, its body, and in its type what it answers with.
///
/// A generated client states each call as a function returning one; nothing is sent until a
/// transport sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call<Answer> {
    /// The method.
    pub method: &'static str,
    /// The path, its segments filled in the order the template names them.
    pub path: String,
    /// The headers, by name.
    pub headers: Vec<(String, String)>,
    /// The query, by name.
    pub query: Vec<(String, String)>,
    /// The body, as JSON.
    pub body: Option<String>,
    answer: PhantomData<fn() -> Answer>,
}

/// What a call whose answer is produced over time answers with: nothing read at once, the body
/// being the transport's to stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Streamed;

/// Reads a value stated as a named product as its fields, leaving out those that hold nothing; a
/// value that is not a product is one field with no name.
fn fields(value: &impl Serialize) -> Vec<(String, String)> {
    match serde_json::to_value(value).unwrap_or(Value::Null) {
        Value::Object(fields) => fields
            .into_iter()
            .filter(|(_, field)| !field.is_null())
            .map(|(name, field)| (name, plain(&field)))
            .collect(),
        Value::Null => Vec::new(),
        other => vec![(String::new(), plain(&other))],
    }
}

/// Writes one value as text: a string as itself, anything else as its JSON.
fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

impl<Answer> Call<Answer> {
    /// Begins a call to the path template, every `{name}` in it still to be filled.
    pub fn new(method: &'static str, template: &str) -> Self {
        Self {
            method,
            path: template.to_owned(),
            headers: Vec::new(),
            query: Vec::new(),
            body: None,
            answer: PhantomData,
        }
    }

    /// Fills the next segment the template leaves open.
    #[must_use]
    pub fn path(mut self, segment: impl Display) -> Self {
        if let (Some(start), Some(end)) = (self.path.find('{'), self.path.find('}')) {
            self.path.replace_range(start..=end, &escaped(&segment.to_string()));
        }
        self
    }

    /// States each field of the value as a header, named as a header is: `x_forwarded_for` is
    /// `x-forwarded-for`.
    #[must_use]
    pub fn header(mut self, value: &impl Serialize) -> Self {
        self.headers.extend(fields(value).into_iter().map(|(name, value)| (name.replace('_', "-"), value)));
        self
    }

    /// States each field of the value as a cookie.
    #[must_use]
    pub fn cookie(mut self, value: &impl Serialize) -> Self {
        let cookies = fields(value).into_iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>();
        if !cookies.is_empty() {
            self.headers.push(("cookie".to_owned(), cookies.join("; ")));
        }
        self
    }

    /// States each field of the value in the query.
    #[must_use]
    pub fn query(mut self, value: &impl Serialize) -> Self {
        self.query.extend(fields(value));
        self
    }

    /// States the value as the body, written as JSON.
    #[must_use]
    pub fn body(mut self, value: &impl Serialize) -> Self {
        self.body = serde_json::to_string(value).ok();
        self.headers.push(("content-type".to_owned(), "application/json".to_owned()));
        self
    }

    /// Returns the same call, its answer read as another type, such as JSON kept to be read again.
    pub fn answering<Other>(&self) -> Call<Other> {
        Call {
            method: self.method,
            path: self.path.clone(),
            headers: self.headers.clone(),
            query: self.query.clone(),
            body: self.body.clone(),
            answer: PhantomData,
        }
    }

    /// Returns what the call asks for under the service's root: its path and query.
    pub fn target(&self) -> String {
        if self.query.is_empty() {
            return self.path.clone();
        }
        let query =
            self.query.iter().map(|(name, value)| format!("{}={}", escaped(name), escaped(value))).collect::<Vec<_>>();
        format!("{}?{}", self.path, query.join("&"))
    }
}

/// Writes text as it goes in a path or a query: what is not a letter, a digit, or one of `-_.~`
/// is escaped.
fn escaped(text: &str) -> String {
    Encoding.percent_encode(text.as_bytes())
}

/// Reads what a service answered to a call as the JSON its answer is written in.
#[derive(Clone, Copy, Debug, Default)]
pub struct Json;

impl<Answer> AnswerAlg<Call<Answer>> for Json
where
    Answer: DeserializeOwned,
{
    type Answer = Answer;

    fn answer_read(&self, _call: &Call<Answer>, said: &str) -> Result<Answer, String> {
        serde_json::from_str(if said.trim().is_empty() { "null" } else { said }).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::Call;
    use serde::Serialize;

    #[derive(Serialize)]
    struct Caller {
        authorization: Option<String>,
        x_forwarded_for: Option<String>,
    }

    #[derive(Serialize)]
    struct Page {
        before: Option<String>,
        after: Option<String>,
    }

    #[test]
    fn a_call_states_each_argument_where_its_endpoint_says() {
        let caller = Caller { authorization: Some("Bearer t".into()), x_forwarded_for: None };
        let call = Call::<()>::new("GET", "/rooms/{room}/messages")
            .header(&caller)
            .path("a b")
            .query(&Page { before: Some("7".into()), after: None });
        assert_eq!(call.target(), "/rooms/a%20b/messages?before=7");
        assert_eq!(call.headers, vec![("authorization".to_owned(), "Bearer t".to_owned())]);
        let posted =
            Call::<()>::new("POST", "/rooms/{room}/messages").path(1).body(&serde_json::json!({ "body": "hi" }));
        assert_eq!(
            (posted.target(), posted.body.as_deref()),
            ("/rooms/1/messages".to_owned(), Some(r#"{"body":"hi"}"#))
        );
    }
}
