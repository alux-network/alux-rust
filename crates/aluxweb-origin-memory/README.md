# aluxweb-origin-memory

Interprets [`aluxweb-origin`](https://docs.rs/aluxweb-origin) in memory: an origin is an [`Origin`] value of its scheme, host, and port, and a scheme is its name. [`Origins`] names the web's schemes, `http` and `ws` in the clear at 80, `https` and `wss` over TLS at 443, HTTP paired with WebSocket, and nothing else; every reading, writing, and question of an origin is the specification's, derived from those.

```rust
use aluxweb_origin::{OriginExt as _, WebSchemeExt as _};
use aluxweb_origin_memory::Origins;

let site = Origins.origin_read("HTTPS://Chat.Example:443/").unwrap();
assert_eq!(Origins.origin_written(&site), "https://chat.example");
assert!(Origins.origin_secure(&site));
assert!(Origins.scheme_is_http(&site.scheme));
assert_eq!(Origins.origin_paired(&site).map(|live| live.to_string()), Some("wss://chat.example".to_owned()));
```

The tests hold it to every law of the specification, for origins of each scheme at their own ports and others, and hold a second interpretation, one that names `ftp` at 21 beside the web's schemes in the clear, to the same laws.
