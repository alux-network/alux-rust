use crate::{AnswerAlg, CallExt, CallFailure, SendAlg};
use alux_ext::ext;
use alux_laws::laws;
use anyhow::{Result, bail, ensure};
use core::fmt::Debug;

/// A call that is sent and answered with a success, which a law reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Successful<Call>(pub Call);

/// What every interpreter that sends a call and reads its reply must do;
/// each law asks the same call twice, so it holds of an interpreter that answers a call alike.
#[ext(name = CallLaws, defunc(via = laws))]
pub impl<This, Call, Answer> This
where
    This: SendAlg<Call> + AnswerAlg<Call, Answer = Answer>,
    Answer: PartialEq + Debug,
{
    /// A call is answered as its reply says: unreachable when it could not be sent,
    /// refused with what was said when its status is not a success, and otherwise read.
    fn a_call_is_answered_as_its_reply_says(&self, call: &Call) -> Result<()> {
        let expected = match self.send_call(call) {
            Err(failure) => Err(CallFailure::Unreachable(failure)),
            Ok((status, said)) if !(200..300).contains(&status) => Err(CallFailure::Refused { status, said }),
            Ok((_, said)) => self.answer_read(call, &said).map_err(CallFailure::Unreadable),
        };
        ensure!(self.answer(call) == expected, "a call was answered otherwise than its reply says");
        Ok(())
    }

    /// A successful reply that reads is the call's answer.
    fn a_successful_reply_is_read(&self, Successful(call): &Successful<Call>) -> Result<()> {
        let Ok((status, said)) = self.send_call(call) else { bail!("the call was not sent") };
        ensure!((200..300).contains(&status), "the call was refused with {status}");
        let read = self.answer_read(call, &said);
        ensure!(read.is_ok(), "the reply did not read");
        ensure!(self.answer(call).ok() == read.ok(), "a successful reply was not the answer");
        Ok(())
    }
}
