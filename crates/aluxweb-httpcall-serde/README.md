# aluxweb-httpcall-serde

`aluxweb-httpcall-serde` interprets `aluxweb-httpcall` with serde. A [`Call<Answer>`](Call) holds the method, the path, headers, query parameters, and a JSON body; each argument is stated where its endpoint says, a value's fields read with `serde_json`, and a path segment or query field percent-encoded with `aluxweb-encoding-plain`. Its type parameter `Answer` is the type of the JSON response, which [`Json`] reads (`aluxweb_httpcall::AnswerAlg`).

```rust
use aluxweb_httpcall_serde::Call;

let call = Call::<()>::new("DELETE", "/messages/{message}").path(7);
assert_eq!(call.method, "DELETE");
assert_eq!(call.target(), "/messages/7");
```

Building a `Call` sends nothing. Generated clients use this: [`aluxweb-httpcall-rust`](https://docs.rs/aluxweb-httpcall-rust) turns an [`alux-http`](https://docs.rs/alux-http) program into one function per route, each returning a `Call`.
