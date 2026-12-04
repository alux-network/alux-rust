use aluxweb_encoding::Base64Alg;
use aluxweb_encoding_plain::Encoding;
use aluxweb_ws::{Close, Decoded, FrameAlg, HandshakeAlg, Opcode, OpcodeExt as _, Role, Sha1Alg};
use sha1::{Digest as _, Sha1};

/// Interprets WebSocket frames, close codes, and the handshake as RFC 6455 writes them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rfc6455;

/// Holds one frame: whether it ends its message, what it carries, and its payload, unmasked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Tells whether this is the message's last frame.
    pub fin: bool,
    /// Names what the frame carries.
    pub opcode: Opcode,
    /// Holds the payload, unmasked.
    pub payload: Vec<u8>,
}

impl FrameAlg for Rfc6455 {
    type Frame = Frame;
    type Code = u16;

    fn frame_make(&self, fin: bool, opcode: Opcode, payload: Vec<u8>) -> Frame {
        Frame { fin, opcode, payload }
    }

    fn frame_fin(&self, frame: &Frame) -> bool {
        frame.fin
    }

    fn frame_opcode(&self, frame: &Frame) -> Opcode {
        frame.opcode
    }

    fn frame_payload(&self, frame: Frame) -> Vec<u8> {
        frame.payload
    }

    fn frame_encode(&self, frame: &Frame, mask: Option<[u8; 4]>) -> Vec<u8> {
        let length = frame.payload.len();
        let mut bytes = vec![u8::from(frame.fin) << 7 | opcode_bits(frame.opcode)];
        let masked = if mask.is_some() { 0x80 } else { 0 };
        match (u8::try_from(length), u16::try_from(length)) {
            (Ok(short @ 0..=125), _) => bytes.push(masked | short),
            (_, Ok(medium)) => {
                bytes.push(masked | 0x7E);
                bytes.extend_from_slice(&medium.to_be_bytes());
            }
            _ => {
                bytes.push(masked | 0x7F);
                bytes.extend_from_slice(&(length as u64).to_be_bytes());
            }
        }
        match mask {
            Some(key) => {
                bytes.extend_from_slice(&key);
                bytes.extend(frame.payload.iter().zip(key.iter().cycle()).map(|(byte, key)| byte ^ key));
            }
            None => bytes.extend_from_slice(&frame.payload),
        }
        bytes
    }

    fn frame_decode(&self, bytes: &[u8], role: Role, limit: usize) -> Decoded<Frame, u16> {
        let [first, second, ..] = *bytes else { return Decoded::Incomplete };
        let refuse = |code, reason: &str| Decoded::Refused(Close { code, reason: reason.to_owned() });
        if first & 0x70 != 0 {
            return refuse(PROTOCOL_ERROR, "reserved bits are set");
        }
        let Some(opcode) = opcode_of(first & 0x0F) else {
            return refuse(PROTOCOL_ERROR, "unknown opcode");
        };
        let fin = first & 0x80 != 0;
        let masked = second & 0x80 != 0;
        if masked != (role == Role::Server) {
            return refuse(PROTOCOL_ERROR, "the frame is masked the wrong way");
        }
        let (length, mut at) = match (second & 0x7F, bytes) {
            (0x7E, [_, _, high, low, ..]) => (u64::from(u16::from_be_bytes([*high, *low])), 4),
            (0x7F, [_, _, extended @ ..]) if extended.len() >= 8 => {
                (extended[..8].iter().fold(0, |length, byte| length << 8 | u64::from(*byte)), 10)
            }
            (0x7E | 0x7F, _) => return Decoded::Incomplete,
            (short, _) => (u64::from(short), 2),
        };
        if opcode.opcode_control() && (!fin || length > 125) {
            return refuse(PROTOCOL_ERROR, "a control frame is fragmented or too long");
        }
        let Some(length) = usize::try_from(length).ok().filter(|length| *length <= limit) else {
            return refuse(TOO_BIG, "the message is too big");
        };
        let key = if masked {
            let Some(&[first, second, third, fourth]) = bytes.get(at..at + 4) else { return Decoded::Incomplete };
            at += 4;
            Some([first, second, third, fourth])
        } else {
            None
        };
        let Some(payload) = bytes.get(at..at + length) else { return Decoded::Incomplete };
        let payload = match key {
            Some(key) => payload.iter().zip(key.iter().cycle()).map(|(byte, key)| byte ^ key).collect(),
            None => payload.to_vec(),
        };
        Decoded::Frame { frame: Frame { fin, opcode, payload }, length: at + length }
    }

    fn close_normal(&self) -> u16 {
        1000
    }

    fn close_going_away(&self) -> u16 {
        1001
    }

    fn close_protocol_error(&self) -> u16 {
        PROTOCOL_ERROR
    }

    fn close_invalid_data(&self) -> u16 {
        1007
    }

    fn close_too_big(&self) -> u16 {
        TOO_BIG
    }

    fn close_code_of(&self, bytes: [u8; 2]) -> u16 {
        u16::from_be_bytes(bytes)
    }

    fn close_code_bytes(&self, code: &u16) -> [u8; 2] {
        code.to_be_bytes()
    }
}

impl Sha1Alg for Rfc6455 {
    fn sha1(&self, bytes: &[u8]) -> [u8; 20] {
        Sha1::digest(bytes).into()
    }
}

impl Base64Alg for Rfc6455 {
    fn base64_write(&self, bytes: &[u8]) -> String {
        Encoding.base64_write(bytes)
    }

    fn base64_read(&self, text: &str) -> Option<Vec<u8>> {
        Encoding.base64_read(text)
    }

    fn base64url_write(&self, bytes: &[u8]) -> String {
        Encoding.base64url_write(bytes)
    }

    fn base64url_read(&self, text: &str) -> Option<Vec<u8>> {
        Encoding.base64url_read(text)
    }
}

impl HandshakeAlg for Rfc6455 {
    fn handshake_guid(&self) -> &'static str {
        "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
    }
}

/// Numbers the close of a peer that broke the protocol.
const PROTOCOL_ERROR: u16 = 1002;
/// Numbers the close of a peer that sent a message larger than the session takes.
const TOO_BIG: u16 = 1009;

fn opcode_bits(opcode: Opcode) -> u8 {
    match opcode {
        Opcode::Continuation => 0x0,
        Opcode::Text => 0x1,
        Opcode::Binary => 0x2,
        Opcode::Close => 0x8,
        Opcode::Ping => 0x9,
        Opcode::Pong => 0xA,
    }
}

fn opcode_of(bits: u8) -> Option<Opcode> {
    Some(match bits {
        0x0 => Opcode::Continuation,
        0x1 => Opcode::Text,
        0x2 => Opcode::Binary,
        0x8 => Opcode::Close,
        0x9 => Opcode::Ping,
        0xA => Opcode::Pong,
        _ => return None,
    })
}
