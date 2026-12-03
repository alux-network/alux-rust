//! Holds a server's and a client's session over `Rfc6455` to every rule `aluxweb-ws` states.

use alux_ext::ext;
use alux_laws::laws;
use alux_laws_check::SubjectLawsExt as _;
use aluxweb_ws::{
    Close, Decoded, FrameAlg as _, HandshakeExt as _, HandshakeRefusal, Message, Opcode, OpcodeExt as _, Partial,
    Received, Role, SessionFramesAlg, Upgrade, WebSocketSessionAlg, WebSocketSessionExt,
};
use aluxweb_ws_bytes::{Frame, Rfc6455};

const NORMAL: u16 = 1000;
const GOING_AWAY: u16 = 1001;
const PROTOCOL_ERROR: u16 = 1002;
const INVALID_DATA: u16 = 1007;
const TOO_BIG: u16 = 1009;

/// Makes a frame that is a whole message or control frame.
fn whole(opcode: Opcode, payload: impl Into<Vec<u8>>) -> Frame {
    Frame { fin: true, opcode, payload: payload.into() }
}

/// Names a close with the code and reason.
fn because(code: u16, reason: &str) -> Close<u16> {
    Close { code, reason: reason.to_owned() }
}

/// Says that nothing was received.
fn nothing() -> Received<u16> {
    Received { messages: Vec::new(), reply: Vec::new(), ended: None }
}

/// Makes a text message.
fn text(text: &str) -> Message {
    Message::Text(text.to_owned())
}

/// What a client sends: masked.
fn sent(frame: &Frame) -> Vec<u8> {
    Rfc6455.frame_encode(frame, Some([0x37, 0xfa, 0x21, 0x3d]))
}

/// Reads what the session answers, as the client does.
fn answered(bytes: &[u8]) -> Vec<Frame> {
    let mut frames = Vec::new();
    let mut at = 0;
    while let Decoded::Frame { frame, length } = Rfc6455.frame_decode(&bytes[at..], Role::Client, usize::MAX) {
        frames.push(frame);
        at += length;
    }
    frames
}

/// Answers each message with itself: the identity of piping one endpoint into another.
#[ext(name = EchoExt)]
impl<This> This
where
    This: WebSocketSessionAlg + SessionFramesAlg<Frames = Rfc6455>,
{
    fn echo(&mut self, arrived: &mut Vec<u8>) -> Vec<u8> {
        let received = self.websocket_read(arrived);
        let mut reply = received.reply;
        for message in received.messages {
            reply.extend(self.websocket_send(message));
        }
        reply
    }
}

/// Starts the session over, as a harness does between laws that end it.
trait FreshSessionAlg {
    fn session_fresh(&mut self);
}

/// What a session does as either end.
#[ext(name = SessionLaws, defunc(via = laws))]
impl<This> This
where
    This: WebSocketSessionAlg + SessionFramesAlg<Frames = Rfc6455> + FreshSessionAlg,
{
    fn frames_read_back_as_written(&mut self) {
        for length in [0, 125, 126, 0xFFFF, 0x10000] {
            let frame = Frame { fin: length % 2 == 0, opcode: Opcode::Binary, payload: vec![7; length] };
            let bytes = sent(&frame);
            assert!(
                Rfc6455.frame_decode(&bytes, Role::Server, usize::MAX) == Decoded::Frame { frame, length: bytes.len() },
                "a masked frame of {length} bytes did not read back as written"
            );
            assert!(
                Rfc6455.frame_decode(&bytes[..bytes.len() - 1], Role::Server, usize::MAX) == Decoded::Incomplete,
                "a frame missing its last byte was not incomplete"
            );
        }
    }

    fn frames_masked_the_wrong_way_are_refused(&mut self) {
        let unmasked = Rfc6455.frame_encode(&whole(Opcode::Text, "hi"), None);
        assert!(
            matches!(
                Rfc6455.frame_decode(&unmasked, Role::Server, 64),
                Decoded::Refused(Close { code: PROTOCOL_ERROR, .. })
            ),
            "a server took an unmasked frame"
        );
        assert!(
            matches!(Rfc6455.frame_decode(&sent(&whole(Opcode::Text, "hi")), Role::Client, 64), Decoded::Refused(_)),
            "a client took a masked frame"
        );
    }

    fn a_message_arrives_whole(&mut self) {
        let mut buffer = sent(&whole(Opcode::Text, "hello"));
        let received = self.websocket_read(&mut buffer);
        assert!(received.messages == [text("hello")], "the message did not arrive: {received:?}");
        assert!(
            received.reply.is_empty() && received.ended.is_none() && buffer.is_empty(),
            "a message did more than arrive"
        );
    }

    fn bytes_wait_for_the_rest_of_their_frame(&mut self) {
        let bytes = sent(&whole(Opcode::Text, "split"));
        let mut buffer = bytes[..4].to_vec();
        assert!(self.websocket_read(&mut buffer) == nothing(), "part of a frame did something");
        buffer.extend_from_slice(&bytes[4..]);
        assert!(self.websocket_read(&mut buffer).messages == [text("split")], "the rest did not complete it");
    }

    fn fragments_complete_one_message(&mut self) {
        let mut buffer = sent(&Frame { fin: false, opcode: Opcode::Text, payload: b"hel".to_vec() });
        buffer.extend(sent(&whole(Opcode::Ping, "?")));
        buffer.extend(sent(&Frame { fin: true, opcode: Opcode::Continuation, payload: b"lo".to_vec() }));
        let received = self.websocket_read(&mut buffer);
        assert!(received.messages == [text("hello")], "the fragments did not make one message: {received:?}");
        assert!(answered(&received.reply) == [whole(Opcode::Pong, "?")], "a ping between fragments went unanswered");
    }

    fn a_ping_is_answered_with_its_payload(&mut self) {
        let received = self.websocket_read(&mut sent(&whole(Opcode::Ping, "beat")));
        assert!(answered(&received.reply) == [whole(Opcode::Pong, "beat")], "the ping was not answered");
    }

    fn a_close_is_answered_once_and_ends_the_session(&mut self) {
        let mut payload = GOING_AWAY.to_be_bytes().to_vec();
        payload.extend_from_slice(b"bye");
        let received = self.websocket_read(&mut sent(&whole(Opcode::Close, payload)));
        assert!(received.ended == Some(because(GOING_AWAY, "bye")), "the close did not end the session");
        let echo = whole(Opcode::Close, GOING_AWAY.to_be_bytes().to_vec());
        assert!(answered(&received.reply) == [echo], "the close was not answered with its code");
        assert!(self.websocket_close(because(NORMAL, "")).is_empty(), "a session that closed sent a second close");
    }

    fn a_session_that_closed_first_does_not_answer_the_close(&mut self) {
        assert!(!self.websocket_close(because(NORMAL, "")).is_empty(), "the close was not sent");
        let received = self.websocket_read(&mut sent(&whole(Opcode::Close, NORMAL.to_be_bytes().to_vec())));
        assert!(received.reply.is_empty() && received.ended.is_some(), "the peer's answering close was answered");
    }

    fn broken_frames_are_refused_with_a_close(&mut self) {
        for (frame, code) in [
            (whole(Opcode::Continuation, "x"), PROTOCOL_ERROR),
            (whole(Opcode::Text, vec![0xff, 0xfe]), INVALID_DATA),
            (whole(Opcode::Close, vec![3]), PROTOCOL_ERROR),
        ] {
            let received = self.websocket_read(&mut sent(&frame));
            assert!(
                received.ended.as_ref().map(|close| close.code) == Some(code),
                "{frame:?} was not refused with {code}"
            );
            assert!(
                answered(&received.reply).first().map(|frame| frame.opcode) == Some(Opcode::Close),
                "the refusal sent no close"
            );
            self.session_fresh();
        }
    }

    fn messages_past_the_limit_are_refused(&mut self) {
        let limit = self.session_limit();
        let received = self.websocket_read(&mut sent(&whole(Opcode::Binary, vec![0; limit + 1])));
        assert!(received.ended.map(|close| close.code) == Some(TOO_BIG), "a frame past the limit was taken");
        self.session_fresh();
        let mut buffer = sent(&Frame { fin: false, opcode: Opcode::Binary, payload: vec![0; limit] });
        buffer.extend(sent(&whole(Opcode::Continuation, vec![0])));
        let received = self.websocket_read(&mut buffer);
        assert!(received.ended.map(|close| close.code) == Some(TOO_BIG), "fragments past the limit were taken");
    }

    fn echo_sends_back_exactly_what_arrived(&mut self) {
        let arrived = [
            whole(Opcode::Text, "one"),
            whole(Opcode::Ping, "beat"),
            Frame { fin: false, opcode: Opcode::Binary, payload: vec![1, 2] },
            whole(Opcode::Continuation, vec![3]),
            whole(Opcode::Text, "three"),
        ];
        let mut buffer: Vec<u8> = arrived.iter().flat_map(sent).collect();
        let reply = self.echo(&mut buffer);
        let messages: Vec<Frame> =
            answered(&reply).into_iter().filter(|frame| !frame.opcode.opcode_control()).collect();
        let expected = [whole(Opcode::Text, "one"), whole(Opcode::Binary, vec![1, 2, 3]), whole(Opcode::Text, "three")];
        assert!(messages == expected, "echo did not send back the messages that arrived, in order: {messages:?}");
        let control: Vec<Frame> = answered(&reply).into_iter().filter(|frame| frame.opcode.opcode_control()).collect();
        assert!(control == [whole(Opcode::Pong, "beat")], "echo answered more than the protocol asks: {control:?}");
    }

    fn echoing_echo_is_echo(&mut self) {
        let arrived = [whole(Opcode::Text, "same"), whole(Opcode::Binary, vec![9])];
        let mut buffer: Vec<u8> = arrived.iter().flat_map(sent).collect();
        let once = answered(&self.echo(&mut buffer));
        self.session_fresh();
        let mut again: Vec<u8> = once.iter().flat_map(sent).collect();
        let twice = answered(&self.echo(&mut again));
        assert!(once == arrived && twice == once, "echo piped into echo is not echo: {once:?} then {twice:?}");
    }
}

/// What a session does as a client.
#[ext(name = ClientLaws, defunc(via = laws))]
impl<This> This
where
    This: WebSocketSessionAlg + SessionFramesAlg<Frames = Rfc6455> + FreshSessionAlg,
{
    fn a_client_masks_what_it_sends_with_fresh_keys(&mut self) {
        assert!(self.session_role() == Role::Client, "this law holds for a client");
        let first = self.websocket_send(text("hello"));
        let second = self.websocket_send(text("hello"));
        for bytes in [&first, &second] {
            assert!(bytes[1] & 0x80 != 0, "a client sent an unmasked frame");
            assert!(
                Rfc6455.frame_decode(bytes, Role::Server, usize::MAX)
                    == Decoded::Frame { frame: whole(Opcode::Text, "hello"), length: bytes.len() },
                "a server did not read what the client sent"
            );
        }
        assert!(first != second, "a client masked two frames with one key");
        let close = self.websocket_close(because(NORMAL, ""));
        assert!(
            matches!(
                Rfc6455.frame_decode(&close, Role::Server, usize::MAX),
                Decoded::Frame { frame: Frame { opcode: Opcode::Close, .. }, .. }
            ),
            "a server did not read the client's close"
        );
    }

    fn a_client_reads_what_a_server_sends_and_answers_masked(&mut self) {
        assert!(self.session_role() == Role::Client, "this law holds for a client");
        let mut buffer = Rfc6455.frame_encode(&whole(Opcode::Text, "ready"), None);
        buffer.extend(Rfc6455.frame_encode(&whole(Opcode::Ping, "beat"), None));
        let received = self.websocket_read(&mut buffer);
        assert!(received.messages == [text("ready")], "the client did not read the server's message");
        assert!(
            Rfc6455.frame_decode(&received.reply, Role::Server, usize::MAX)
                == Decoded::Frame { frame: whole(Opcode::Pong, "beat"), length: received.reply.len() },
            "the client's pong was not a masked pong with the ping's payload"
        );
    }

    fn a_client_refuses_masked_frames(&mut self) {
        assert!(self.session_role() == Role::Client, "this law holds for a client");
        let received = self.websocket_read(&mut sent(&whole(Opcode::Text, "from a client?")));
        assert!(received.messages.is_empty(), "a client took a masked frame");
        assert!(received.ended.map(|close| close.code) == Some(PROTOCOL_ERROR), "the masked frame was not refused");
        assert!(
            matches!(
                Rfc6455.frame_decode(&received.reply, Role::Server, usize::MAX),
                Decoded::Frame { frame: Frame { opcode: Opcode::Close, .. }, .. }
            ),
            "the refusal was not a masked close"
        );
    }
}

/// Holds one session's memory, as either end, with a small limit.
struct Session {
    role: Role,
    partial: Option<Partial>,
    closing: bool,
    masks: u8,
}

impl Session {
    fn new(role: Role) -> Self {
        Session { role, partial: None, closing: false, masks: 0 }
    }
}

impl WebSocketSessionAlg for Session {
    fn session_role(&self) -> Role {
        self.role
    }

    fn session_limit(&self) -> usize {
        64
    }

    fn session_mask(&mut self) -> [u8; 4] {
        self.masks = self.masks.wrapping_add(1);
        [self.masks, 0x5a, self.masks.wrapping_mul(7), 0xc3]
    }

    fn session_partial_take(&mut self) -> Option<Partial> {
        self.partial.take()
    }

    fn session_partial_keep(&mut self, partial: Partial) {
        self.partial = Some(partial);
    }

    fn session_closing(&self) -> bool {
        self.closing
    }

    fn session_close_sent(&mut self) {
        self.closing = true;
    }
}

impl SessionFramesAlg for Session {
    type Frames = Rfc6455;

    fn session_frames(&self) -> &Rfc6455 {
        &Rfc6455
    }
}

impl FreshSessionAlg for Session {
    fn session_fresh(&mut self) {
        *self = Session::new(self.role);
    }
}

#[test]
fn a_server_session_obeys_the_session_laws() {
    (|| Session::new(Role::Server)).check().obeys(session_laws());
}

#[test]
fn a_client_session_obeys_the_client_laws() {
    (|| Session::new(Role::Client)).check().obeys(client_laws());
}

fn upgrade(headers: &[(&str, &str)]) -> Upgrade {
    let headers = headers.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
    Upgrade { method: "GET".to_owned(), headers }
}

#[test]
fn the_handshake_answers_the_key_as_the_protocol_states() {
    let asked = upgrade(&[
        ("Upgrade", "websocket"),
        ("Connection", "keep-alive, Upgrade"),
        ("Sec-WebSocket-Version", "13"),
        ("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ=="),
    ]);
    assert_eq!(Rfc6455.websocket_handshake(&asked), Ok("s3pPLMBiTxaQ9kYGzzhZRbK+xOo=".to_owned()));
}

#[test]
fn the_handshake_refuses_what_is_not_an_upgrade() {
    let base = [("Upgrade", "websocket"), ("Connection", "Upgrade"), ("Sec-WebSocket-Version", "13")];
    assert_eq!(Rfc6455.websocket_handshake(&upgrade(&base[1..])), Err(HandshakeRefusal::NotAnUpgrade));
    assert_eq!(Rfc6455.websocket_handshake(&upgrade(&base[..2])), Err(HandshakeRefusal::UnsupportedVersion));
    assert_eq!(Rfc6455.websocket_handshake(&upgrade(&base)), Err(HandshakeRefusal::InvalidKey));
    let short = [base[0], base[1], base[2], ("Sec-WebSocket-Key", "c2hvcnQ=")];
    assert_eq!(Rfc6455.websocket_handshake(&upgrade(&short)), Err(HandshakeRefusal::InvalidKey));
}

#[test]
fn a_client_asks_with_a_key_the_server_accepts() {
    let key = Rfc6455.websocket_client_key(*b"the sample nonce");
    assert_eq!(key, "dGhlIHNhbXBsZSBub25jZQ==");
    let mut asked = upgrade(&[]);
    asked.headers = Rfc6455.websocket_client_headers(&key);
    let accept = Rfc6455.websocket_handshake(&asked).expect("the server accepts what the client asks");
    assert!(Rfc6455.websocket_accepts(&key, &accept));
    assert!(!Rfc6455.websocket_accepts(&key, "s3pPLMBiTxaQ9kYGzzhZRbK+xOo"));
}

#[test]
fn a_websocket_address_is_read_from_its_uri() {
    use aluxweb_origin::{OriginExt as _, WebSchemesAlg as _};
    use aluxweb_origin_memory::{Origin, Origins};
    use aluxweb_ws::{WebSocketAddress, WebSocketAddressExt as _};
    let plain = Origins.websocket_address("ws://Chat.Example/api/live?x=1").unwrap();
    let origin = Origin { scheme: Origins.scheme_ws(), host: "chat.example".to_owned(), port: 80 };
    assert_eq!(plain, WebSocketAddress { origin, resource: "/api/live?x=1".to_owned() });
    let secure = Origins.websocket_address("WSS://chat.example:8443").unwrap();
    assert_eq!((Origins.origin_secure(&secure.origin), secure.resource.as_str()), (true, "/"));
    assert_eq!(Origins.origin_authority(&secure.origin), "chat.example:8443");
    assert_eq!(Origins.websocket_address("ws://[::1]:4000?live").unwrap().resource, "/?live");
}

#[test]
fn anything_but_a_websocket_uri_is_no_address() {
    use aluxweb_origin_memory::Origins;
    use aluxweb_ws::WebSocketAddressExt as _;
    for uri in [
        "http://chat.example",
        "chat.example",
        "ws://",
        "ws://a@chat.example",
        "ws://chat.example/#x",
        "ws://chat.example:port",
    ] {
        assert!(Origins.websocket_address(uri).is_none(), "{uri}");
    }
}

/// Interprets a surface as its endpoints, each its path and operation.
struct Listed;

impl aluxweb_ws::WebSocketRouteAlg<&'static str> for Listed {
    type Route = Vec<String>;

    fn websocket_initial(&self) -> Vec<String> {
        Vec::new()
    }

    fn websocket_merge(&self, mut left: Vec<String>, right: Vec<String>) -> Vec<String> {
        left.extend(right);
        left
    }

    fn websocket_at(&self, path: String, operation: &'static str) -> Vec<String> {
        vec![format!("{path}:{operation}")]
    }
}

#[test]
fn routes_merge_with_the_initial_one_as_neutral() {
    use aluxweb_ws::WebSocketRouteAlg as _;
    let live = Listed.websocket_at("/live".to_owned(), "live");
    let both = Listed.websocket_merge(live.clone(), Listed.websocket_at("/echo".to_owned(), "echo"));
    assert_eq!(Listed.websocket_merge(Listed.websocket_initial(), live.clone()), live);
    assert_eq!(both, ["/live:live", "/echo:echo"]);
}
