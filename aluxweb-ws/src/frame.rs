use crate::{Close, Role};
use alux_ext::ext;

/// Writes and reads frames as RFC 6455 lays them out in bytes, and names the close codes a
/// session ends with; the interpreter chooses how a frame is held and assigns each code its
/// number.
pub trait FrameAlg {
    /// Holds one frame: whether it ends its message, what it carries, and its payload, unmasked.
    type Frame;
    /// Holds a close code.
    type Code;

    /// Makes a frame from whether it ends its message, what it carries, and its payload.
    fn frame_make(&self, fin: bool, opcode: Opcode, payload: Vec<u8>) -> Self::Frame;

    /// Tells whether this is the message's last frame.
    fn frame_fin(&self, frame: &Self::Frame) -> bool;

    /// Names what the frame carries.
    fn frame_opcode(&self, frame: &Self::Frame) -> Opcode;

    /// Takes the frame's payload, unmasked.
    fn frame_payload(&self, frame: Self::Frame) -> Vec<u8>;

    /// Writes the frame as bytes, masking its payload with the key when one is given, as a
    /// client must.
    fn frame_encode(&self, frame: &Self::Frame, mask: Option<[u8; 4]>) -> Vec<u8>;

    /// Reads the frame at the front of the bytes, as the end in the role receives it: a server
    /// takes only masked frames and a client only unmasked ones, and neither takes one longer than
    /// the limit, reserved bits, an unknown opcode, or a control frame that is fragmented or longer
    /// than 125 bytes.
    fn frame_decode(&self, bytes: &[u8], role: Role, limit: usize) -> Decoded<Self::Frame, Self::Code>;

    /// Names the close of a session that did what it was for.
    fn close_normal(&self) -> Self::Code;

    /// Names the close of an endpoint going away, such as a server shutting down.
    fn close_going_away(&self) -> Self::Code;

    /// Names the close of a peer that broke the protocol.
    fn close_protocol_error(&self) -> Self::Code;

    /// Names the close of a peer that sent text that is not UTF-8.
    fn close_invalid_data(&self) -> Self::Code;

    /// Names the close of a peer that sent a message larger than the session takes.
    fn close_too_big(&self) -> Self::Code;

    /// Reads the code a close frame's payload begins with.
    fn close_code_of(&self, bytes: [u8; 2]) -> Self::Code;

    /// Writes the code as a close frame's payload begins with it.
    fn close_code_bytes(&self, code: &Self::Code) -> [u8; 2];
}

/// Derives frames that are whole messages or control frames.
#[ext(name = FrameExt)]
pub impl<This, Frame> This
where
    This: FrameAlg<Frame = Frame>,
{
    /// Makes a frame that is a whole message or control frame.
    fn frame_whole(&self, opcode: Opcode, payload: impl Into<Vec<u8>>) -> Frame {
        self.frame_make(true, opcode, payload.into())
    }
}

/// Derives what an opcode means for the session.
#[ext(name = OpcodeExt)]
pub impl Opcode {
    /// Tells whether the frame controls the session rather than carrying a message.
    fn opcode_control(&self) -> bool {
        matches!(self, Opcode::Close | Opcode::Ping | Opcode::Pong)
    }
}

/// Names what a frame carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opcode {
    /// Continues a message a text or binary frame began.
    Continuation,
    /// Begins, or is, a text message.
    Text,
    /// Begins, or is, a binary message.
    Binary,
    /// Ends the session.
    Close,
    /// Asks the peer to answer with a pong.
    Ping,
    /// Answers a ping.
    Pong,
}

/// Says what the front of a byte stream holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decoded<Frame, Code> {
    /// A whole frame, and how many bytes it took.
    Frame {
        /// The frame.
        frame: Frame,
        /// How many bytes of the stream it took.
        length: usize,
    },
    /// Not a whole frame yet: more bytes are needed.
    Incomplete,
    /// Something the session must refuse, closing with the reason.
    Refused(Close<Code>),
}

/// Holds the message a session is reassembling from its frames.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Partial {
    /// Tells whether the message is binary rather than text.
    pub binary: bool,
    /// Holds what has arrived so far.
    pub bytes: Vec<u8>,
}
