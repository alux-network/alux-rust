//! Holds two plain interpreters of calls to the laws: one replying to paths from a table, one
//! replying to a number with a status of its own.

use alux_laws_check::SubjectLawsExt as _;
use aluxweb_httpcall::{AnswerAlg, SendAlg, Successful, call_laws};

/// Replies to `/rooms` with a list, `/secret` with a refusal, `/garbled` with what does not read,
/// and to anything else by being unreachable; an answer is the words replied.
struct Paths;

impl SendAlg<&'static str> for Paths {
    fn send_call(&self, call: &&'static str) -> Result<(u16, String), String> {
        match *call {
            "/rooms" => Ok((200, "all-talk lobby".to_owned())),
            "/secret" => Ok((403, "Forbidden".to_owned())),
            "/garbled" => Ok((200, String::new())),
            _ => Err("connection refused".to_owned()),
        }
    }
}

impl AnswerAlg<&'static str> for Paths {
    type Answer = Vec<String>;

    fn answer_read(&self, _: &&'static str, said: &str) -> Result<Vec<String>, String> {
        if said.is_empty() {
            Err("nothing was said".to_owned())
        } else {
            Ok(said.split(' ').map(str::to_owned).collect())
        }
    }
}

/// Replies to a number with it as its status and its double as what is said, reading the answer
/// as a number; a call of zero is unreachable.
struct Numbers;

impl SendAlg<u16> for Numbers {
    fn send_call(&self, call: &u16) -> Result<(u16, String), String> {
        if *call == 0 { Err("no route".to_owned()) } else { Ok((*call, (u32::from(*call) * 2).to_string())) }
    }
}

impl AnswerAlg<u16> for Numbers {
    type Answer = u32;

    fn answer_read(&self, _: &u16, said: &str) -> Result<u32, String> {
        said.parse().map_err(|_| format!("{said} is no number"))
    }
}

#[test]
fn paths_are_answered_as_their_replies_say() {
    (|| Paths)
        .check()
        .inputs(|| vec!["/rooms", "/secret", "/garbled", "/elsewhere"])
        .input(Successful("/rooms"))
        .obeys(call_laws());
}

#[test]
fn numbers_are_answered_as_their_replies_say() {
    (|| Numbers).check().inputs(|| vec![0_u16, 200, 204, 301, 404, 500]).input(Successful(201_u16)).obeys(call_laws());
}
