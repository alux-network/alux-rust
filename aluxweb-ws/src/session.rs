use crate::{Decoded, FrameAlg, FrameExt as _, Opcode, Partial};
use alux_ext::ext;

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

/// Carries the interpreter of frames a session writes and reads its bytes with.
pub trait SessionFramesAlg {
    /// Interprets the session's frames.
    type Frames;

    /// Returns the interpreter of the session's frames.
    fn session_frames(&self) -> &Self::Frames;
}

/// Derives a WebSocket session from what it remembers: what each frame received does to it and
/// what it answers, and the bytes each message or close it sends becomes. Nothing here reads or
/// writes a connection; whoever holds one hands the bytes over and sends what comes back.
#[ext(name = WebSocketSessionExt)]
pub impl<This, Frames, Frame, Code> This
where
    This: WebSocketSessionAlg + SessionFramesAlg<Frames = Frames>,
    Frames: FrameAlg<Frame = Frame, Code = Code>,
    Code: Clone,
{
    /// Reads every whole frame at the front of the buffer, leaving the rest for more bytes to
    /// complete, and says what they did: the messages they completed, the answer to send, and the
    /// close that ended the session, if one did.
    fn websocket_read(&mut self, buffer: &mut Vec<u8>) -> Received<Code> {
        let mut received = Received { messages: Vec::new(), reply: Vec::new(), ended: None };
        while received.ended.is_none() {
            match self.session_frames().frame_decode(buffer, self.session_role(), self.session_limit()) {
                Decoded::Incomplete => break,
                Decoded::Refused(close) => {
                    buffer.clear();
                    received.reply.extend(self.websocket_close(close.clone()));
                    received.ended = Some(close);
                }
                Decoded::Frame { frame, length } => {
                    buffer.drain(..length);
                    self.websocket_receive(frame, &mut received);
                }
            }
        }
        received
    }

    /// Receives one frame: a ping is answered with a pong carrying its payload, a close is answered
    /// with a close unless this end sent one already and ends the session, and a text or binary
    /// frame, with the continuations after it, completes a message. A continuation with nothing to
    /// continue, a message begun inside another, a close with a one-byte payload, text that is not
    /// UTF-8, or a message grown past the limit is refused with a close.
    fn websocket_receive(&mut self, frame: Frame, received: &mut Received<Code>) {
        let refuse = |this: &mut This, received: &mut Received<Code>, close: Close<Code>| {
            this.session_partial_take();
            received.reply.extend(this.websocket_close(close.clone()));
            received.ended = Some(close);
        };
        let frames = self.session_frames();
        let because = |code: Code, reason: &str| Close { code, reason: reason.to_owned() };
        let (fin, opcode) = (frames.frame_fin(&frame), frames.frame_opcode(&frame));
        let payload = frames.frame_payload(frame);
        match opcode {
            Opcode::Ping if !self.session_closing() => {
                let pong = self.session_frames().frame_whole(Opcode::Pong, payload);
                received.reply.extend(self.websocket_frame(&pong));
            }
            Opcode::Ping | Opcode::Pong => {}
            Opcode::Close => {
                let frames = self.session_frames();
                let close = match payload.as_slice() {
                    [] => because(frames.close_normal(), ""),
                    [_] => {
                        let close = because(frames.close_protocol_error(), "a close is one byte");
                        return refuse(self, received, close);
                    }
                    [high, low, reason @ ..] => {
                        let Ok(reason) = std::str::from_utf8(reason) else {
                            let close = because(frames.close_invalid_data(), "the reason is not UTF-8");
                            return refuse(self, received, close);
                        };
                        because(frames.close_code_of([*high, *low]), reason)
                    }
                };
                if !self.session_closing() {
                    received.reply.extend(self.websocket_close(because(close.code.clone(), "")));
                }
                received.ended = Some(close);
            }
            Opcode::Text | Opcode::Binary | Opcode::Continuation => {
                let partial = match (opcode, self.session_partial_take()) {
                    (Opcode::Continuation, Some(mut partial)) => {
                        partial.bytes.extend(payload);
                        partial
                    }
                    (Opcode::Continuation, None) => {
                        let close = because(self.session_frames().close_protocol_error(), "nothing to continue");
                        return refuse(self, received, close);
                    }
                    (_, Some(_)) => {
                        let reason = "a message began inside another";
                        let close = because(self.session_frames().close_protocol_error(), reason);
                        return refuse(self, received, close);
                    }
                    (opcode, None) => Partial { binary: opcode == Opcode::Binary, bytes: payload },
                };
                if partial.bytes.len() > self.session_limit() {
                    let close = because(self.session_frames().close_too_big(), "the message is too big");
                    return refuse(self, received, close);
                }
                if !fin {
                    self.session_partial_keep(partial);
                } else if partial.binary {
                    received.messages.push(Message::Binary(partial.bytes));
                } else {
                    let Ok(text) = String::from_utf8(partial.bytes) else {
                        let close = because(self.session_frames().close_invalid_data(), "the text is not UTF-8");
                        return refuse(self, received, close);
                    };
                    received.messages.push(Message::Text(text));
                }
            }
        }
    }

    /// Returns the bytes that send the message, as one frame.
    fn websocket_send(&mut self, message: Message) -> Vec<u8> {
        let frame = match message {
            Message::Text(text) => self.session_frames().frame_whole(Opcode::Text, text.into_bytes()),
            Message::Binary(bytes) => self.session_frames().frame_whole(Opcode::Binary, bytes),
        };
        self.websocket_frame(&frame)
    }

    /// Returns the bytes that close the session for the reason, and remembers this end sent its
    /// close; it sends nothing after.
    fn websocket_close(&mut self, close: Close<Code>) -> Vec<u8> {
        if self.session_closing() {
            return Vec::new();
        }
        self.session_close_sent();
        let mut payload = self.session_frames().close_code_bytes(&close.code).to_vec();
        payload.extend(close.reason.into_bytes().into_iter().take(123));
        let frame = self.session_frames().frame_whole(Opcode::Close, payload);
        self.websocket_frame(&frame)
    }

    /// Returns the bytes of a frame this end sends: masked when it is a client.
    fn websocket_frame(&mut self, frame: &Frame) -> Vec<u8> {
        let mask = (self.session_role() == Role::Client).then(|| self.session_mask());
        self.session_frames().frame_encode(frame, mask)
    }

    /// Names an ordinary, successful close.
    fn websocket_normal(&self) -> Close<Code> {
        Close { code: self.session_frames().close_normal(), reason: String::new() }
    }

    /// Names the close of an endpoint going away, such as a server shutting down.
    fn websocket_going_away(&self) -> Close<Code> {
        Close { code: self.session_frames().close_going_away(), reason: String::new() }
    }
}

/// Says which end of a session this is. A client masks every frame it sends and a server none, so
/// each end refuses a frame masked the other way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The end that accepted the upgrade.
    Server,
    /// The end that asked for it.
    Client,
}

/// Carries one application message through a WebSocket session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// Carries UTF-8 text.
    Text(String),
    /// Carries binary data.
    Binary(Vec<u8>),
}

/// Explains why a WebSocket session ended: a close code and, when there is one, a reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Close<Code> {
    /// Gives the protocol close code.
    pub code: Code,
    /// Gives the human-readable reason, when there is one.
    pub reason: String,
}

/// Says what received bytes did to a session: the messages they completed, the bytes to send in
/// answer, and how the session ended, if it did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Received<Code> {
    /// The messages completed, in order.
    pub messages: Vec<Message>,
    /// The bytes to send the peer in answer: pongs, and a close.
    pub reply: Vec<u8>,
    /// How the session ended, when it did; nothing is read or sent after.
    pub ended: Option<Close<Code>>,
}
