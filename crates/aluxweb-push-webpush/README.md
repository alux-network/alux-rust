# aluxweb-push-webpush

`aluxweb-push-webpush` carries out [`aluxweb-push`](https://docs.rs/aluxweb-push)'s pushes over the Web Push protocol [`aluxweb-webpush`](https://docs.rs/aluxweb-webpush) states, the one every browser's push service speaks: [`WebPush::send`] encrypts a payload to a browser's [`Subscription`] ([`encrypt`], RFC 8291's `aes128gcm`) with a fresh key and salt, identifies the server with [`Vapid`] (RFC 8292), and posts it to the subscription's endpoint (RFC 8030). [`Crypto`] answers the protocol's primitives with the `RustCrypto` crates and is held to its laws. It answers [`PushServiceAlg`] with the server's VAPID public key, and its [`Delivery`] says whether the push service took it, whether the subscription is gone and to be forgotten, or why it failed.

A browser subscribes with [`Vapid::public_key`] as its `applicationServerKey`, so a server keeps one key pair for as long as its subscriptions live, such as in a file [`Vapid::open`] reads or makes.

```rust
use aluxweb_push_webpush::{Subscription, Vapid, encrypt};

let vapid = Vapid::generate("mailto:ops@example.com");
assert_eq!(vapid.public_key().len(), 87);

let browser = Subscription {
    endpoint: "https://push.example.net/push/abc".to_owned(),
    p256dh: "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4".to_owned(),
    auth: "BTBZMqHH6r4Tts7J_aSIgg".to_owned(),
};
let body = encrypt(&browser, b"{\"title\":\"Hello\"}").unwrap();
// The salt, the record size, the server's one-time public key, then the sealed record.
assert_eq!(body.len(), 16 + 4 + 1 + 65 + 17 + 1 + 16);
```

[`Delivery`]: aluxweb_push::Delivery
[`PushServiceAlg`]: aluxweb_push::PushServiceAlg
