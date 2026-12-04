# aluxweb-httpcall

`aluxweb-httpcall` states what an HTTP call means to whoever makes it: a call is sent and the service answers with a status and a body, which is read as what the call answers with, or the call fails. What a call is, how it is written, and how its answer is read are the interpreter's.

```rust ignore
/// Sends one call and gives back what the service answered: its status and its body.
pub trait SendAlg<Call> {
    /// Sends the call.
    ///
    /// # Errors
    ///
    /// Says why the service could not be asked.
    fn send_call(&self, call: &Call) -> Result<(u16, String), String>;
}

/// Reads what a service answered to a call as what the call answers with.
pub trait AnswerAlg<Call> {
    /// What the call answers with.
    type Answer;

    /// Reads the body the service answered with.
    ///
    /// # Errors
    ///
    /// Says why the body is not what the call answers with.
    fn answer_read(&self, call: &Call, said: &str) -> Result<Self::Answer, String>;
}
```

[`CallExt::answer`] sends the call and reads its answer, or returns a [`CallFailure`]:

| Failure | When |
| --- | --- |
| `Unreachable(reason)` | The request could not be sent |
| `Refused { status, said }` | The status is not 2xx; `said` is the response body |
| `Unreadable(reason)` | The body is not what the call answers with |

[`aluxweb-httpcall-serde`](https://docs.rs/aluxweb-httpcall-serde) interprets a call as a value built with serde, its answer read as JSON; [`aluxweb-httpcall-rust`](https://docs.rs/aluxweb-httpcall-rust) turns an [`alux-http`](https://docs.rs/alux-http) program into one function per route, each returning one. Connection reuse, retries, TLS, and async are up to the `SendAlg` implementation.

## Laws

The laws of answering a call are [`CallLaws`], whose program is [`call_laws()`], checked by [`alux-laws-check`](https://docs.rs/alux-laws-check): a call is answered as its reply says, and a [`Successful`] call's reply is read as its answer. The laws compile under the `laws` feature, which an interpreter enables in its `[dev-dependencies]`.
