# aluxweb-ws-bytes

`aluxweb-ws-bytes` interprets the byte layer of `aluxweb-ws`: `Rfc6455` writes and reads frames as RFC 6455 lays them out (a frame's header, its 7-, 16-, or 64-bit length, and the client's mask), numbers each close code as the protocol does (1000 normal, 1001 going away, 1002 protocol error, 1007 invalid data, 1009 too big), and answers the opening handshake with SHA-1, the protocol's GUID, and `aluxweb-encoding-plain`. A session keeps its own memory and names `Rfc6455` as the interpreter of its frames.

```rust
use aluxweb_ws::{
    FrameAlg as _, FrameExt as _, Message, Opcode, Partial, Role, SessionFramesAlg, WebSocketSessionAlg,
    WebSocketSessionExt as _,
};
use aluxweb_ws_bytes::Rfc6455;

#[derive(Default)]
struct Session {
    partial: Option<Partial>,
    closing: bool,
}

impl WebSocketSessionAlg for Session {
    fn session_role(&self) -> Role { Role::Server }
    fn session_limit(&self) -> usize { 1024 }
    fn session_mask(&mut self) -> [u8; 4] { [0; 4] }
    fn session_partial_take(&mut self) -> Option<Partial> { self.partial.take() }
    fn session_partial_keep(&mut self, partial: Partial) { self.partial = Some(partial) }
    fn session_closing(&self) -> bool { self.closing }
    fn session_close_sent(&mut self) { self.closing = true }
}

impl SessionFramesAlg for Session {
    type Frames = Rfc6455;

    fn session_frames(&self) -> &Rfc6455 { &Rfc6455 }
}

// What a client sent: a ping, then a text message, both masked as clients must.
let mut bytes = Rfc6455.frame_encode(&Rfc6455.frame_whole(Opcode::Ping, "beat"), Some([1, 2, 3, 4]));
bytes.extend(Rfc6455.frame_encode(&Rfc6455.frame_whole(Opcode::Text, "hello"), Some([5, 6, 7, 8])));

let mut session = Session::default();
let received = session.websocket_read(&mut bytes);
assert_eq!(received.messages, [Message::Text("hello".to_owned())]);
assert_eq!(received.reply, Rfc6455.frame_encode(&Rfc6455.frame_whole(Opcode::Pong, "beat"), None));
assert_eq!(received.ended, None);

// Ending it: the bytes of the close frame, after which the session sends nothing more.
let close = session.websocket_normal();
assert!(!session.websocket_close(close.clone()).is_empty());
assert!(session.websocket_close(close).is_empty());
```

Its tests hold a server's and a client's session over `Rfc6455` to every rule `aluxweb-ws` states.
