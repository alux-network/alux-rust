# aluxweb-httpcall-rust

Interprets an [`alux-http`](https://docs.rs/alux-http) program as the Rust client that calls it, the way [`alux-http-typescript`](https://docs.rs/alux-http-typescript) interprets it as a TypeScript one. The same program an executing interpretation answers is read from the other side: each operation's method, its path template, where each of its arguments goes, and what it answers with. Nothing about the surface is written a second time, so a client and a service cannot disagree about it.

[`RsHttpClient`] folds a program into an [`RsModule`], and [`RsModule::render`] writes it: one function per operation, named after it, documented as it is, returning an [`aluxweb_httpcall_serde::Call`](https://docs.rs/aluxweb-httpcall-serde) value that says everything the request carries. Sending it is a transport's: anything answering `aluxweb_httpcall::SendAlg`.

```text
/// Posts a message to a room.
pub fn post(caller: &Caller, session: &SessionCookie, room: &str, text: &NewText) -> aluxweb_httpcall_serde::Call<MessageView> {
    aluxweb_httpcall_serde::Call::new("POST", "/rooms/{room}/messages").header(caller).cookie(session).path(room).body(text)
}
```

Types are named as code importing them writes them (`Vec<UserView>`, not its full path), so the module is rendered with the imports that bring them in. A failure an operation states is the call's `Err`, so a `Result` answers with its success.
