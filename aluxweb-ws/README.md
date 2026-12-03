# aluxweb-ws

`aluxweb-ws` states what the WebSocket protocol ([RFC 6455](https://www.rfc-editor.org/rfc/rfc6455)) means: which requests become sessions, how a session's bytes become frames and messages, and what each end answers. It does no I/O. Whoever holds the connection hands it the bytes that arrived and sends the bytes it returns, so the same session runs over a socket, an in-memory buffer, or a test.

```rust ignore
/// Keeps what one WebSocket session remembers between frames.
pub trait WebSocketSessionAlg {
    /// Returns which end of the session this is.
    fn session_role(&self) -> Role;

    /// Returns the largest message, in bytes, the session takes.
    fn session_limit(&self) -> usize;

    /// Returns a fresh masking key for a frame this end sends, which only a client needs.
    fn session_mask(&mut self) -> [u8; 4];

    /// Takes the message being reassembled, if any, leaving none.
    fn session_partial_take(&mut self) -> Option<Partial>;

    /// Keeps the message being reassembled.
    fn session_partial_keep(&mut self, partial: Partial);

    /// Tells whether this end sent its close.
    fn session_closing(&self) -> bool;

    /// Remembers that this end sent its close.
    fn session_close_sent(&mut self);
}
```

Everything a session does is derived from that. A term written over the algebra holds for every session, whoever keeps it and whatever carries its bytes; this one answers each message with itself:

```rust
use alux_ext::ext;
use aluxweb_ws::{FrameAlg, SessionFramesAlg, WebSocketSessionAlg, WebSocketSessionExt};

#[ext(name = EchoExt)]
pub impl<This, Frames, Code> This
where
    This: WebSocketSessionAlg + SessionFramesAlg<Frames = Frames>,
    Frames: FrameAlg<Code = Code>,
    Code: Clone,
{
    /// Reads what arrived and returns the bytes to send back: the protocol's own answers (pongs,
    /// a close), then every message it completed, echoed.
    fn echo(&mut self, arrived: &mut Vec<u8>) -> Vec<u8> {
        let received = self.websocket_read(arrived);
        let mut reply = received.reply;
        for message in received.messages {
            reply.extend(self.websocket_send(message));
        }
        reply
    }
}
```

## Echo is the identity

Read an endpoint as a function from the messages that arrive to the messages it sends. Endpoints then compose two ways, and each way has its neutral endpoint:

| Composing | Means | Neutral endpoint |
| --- | --- | --- |
| Piping | `a ∘ b`: what one endpoint sends is what the next one reads | Echo: every message sent back as it came, `echo ∘ e = e = e ∘ echo` |
| Merging | `a + b`: both read every message, and what both send goes out | Silence: reads everything, sends nothing; for routes, [`WebSocketRouteAlg::websocket_initial`] |

Echo is neutral only because the protocol's own answers live below messages. A ping is answered with a pong by [`websocket_read`](WebSocketSessionExt::websocket_read) itself, in its `reply`, and never reaches an endpoint; if it did, echo piped into echo would answer it twice. The laws hold `echo` to this: it sends back exactly the messages that arrived, in order and reassembled from their fragments, plus only the pongs and close the protocol asks for, and echo piped into echo sends what echo does.

## A session

A session is two streams of messages, one each way, between a client and a server, until one of them closes it. On the wire each message is one or more frames, and a few frames control the session instead of carrying messages:

| Frame | Means | The receiving end |
| --- | --- | --- |
| Text, Binary | A message, or its first part | Waits for its continuations, then has the message |
| Continuation | The next part of a message | Appends it; the last part completes the message |
| Ping | Are you there? | Answers with a pong carrying the same payload |
| Pong | Here I am | Nothing |
| Close | The session ends, with a code and a reason | Answers with a close, unless it closed first, and stops |

[`WebSocketSessionAlg`] is what a session remembers between frames: which end it is ([`Role`]), the largest message it takes, the message it is reassembling, and whether it sent its close. [`WebSocketSessionExt`] derives everything else from that: [`websocket_read`](WebSocketSessionExt::websocket_read) turns received bytes into the messages they complete, the bytes to answer with, and the close that ended the session, if one did; [`websocket_send`](WebSocketSessionExt::websocket_send) and [`websocket_close`](WebSocketSessionExt::websocket_close) give the bytes of a message or a close to send.

## What is refused

A session closes, with the code the protocol gives, on any of these:

| Received | Close code |
| --- | --- |
| A frame masked the wrong way (a client masks every frame, a server none), reserved bits, an unknown opcode | 1002, protocol error |
| A control frame that is fragmented or longer than 125 bytes, a close with a one-byte payload | 1002 |
| A continuation with nothing to continue, or a message begun inside another | 1002 |
| Text, or a close reason, that is not UTF-8 | 1007, invalid data |
| A message longer than the session's limit, in one frame or across several | 1009, too big |

Bytes that are not yet a whole frame stay in the buffer until more arrive, so a connection may hand them over however they come.

## Frames and the handshake

[`FrameAlg`] is the wire format: it makes and takes apart frames, writes and reads them as bytes, and names the close codes; `aluxweb-ws-bytes` lays them out as RFC 6455 does. A session names the interpreter of its frames through [`SessionFramesAlg`].

A request becomes a session when it is a `GET` asking to upgrade its connection to `websocket`, at version 13, with a 16-byte key. [`HandshakeExt::websocket_handshake`] checks that and returns the `Sec-WebSocket-Accept` value that answers the key: the key's SHA-1 digest with the protocol's GUID, in base64. An interpreter supplies SHA-1 ([`Sha1Alg`]), base64 (`aluxweb_encoding::Base64Alg`), and the GUID ([`HandshakeAlg`]).

## Endpoints

A WebSocket surface is a term over [`WebSocketRouteAlg`]: each endpoint is an operation at a path ([`websocket_at`](WebSocketRouteAlg::websocket_at)), and routes merge with [`websocket_initial`](WebSocketRouteAlg::websocket_initial) as the neutral one.

## A session

`aluxweb-ws-bytes` shows a session in memory over its frames, and its tests state each rule above as a law.
