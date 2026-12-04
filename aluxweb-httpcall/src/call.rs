use alux_ext::ext;

/// Sends one call and gives back what the service answered: its status and its body.
pub trait SendAlg<Call> {
    /// Sends the call.
    ///
    /// # Errors
    ///
    /// Says why the service could not be asked.
    fn send_call(&self, call: &Call) -> Result<(u16, String), String>;
}

/// Reads what a service answered to a call as what the call answers with.
pub trait AnswerAlg<Call> {
    /// What the call answers with.
    type Answer;

    /// Reads the body the service answered with.
    ///
    /// # Errors
    ///
    /// Says why the body is not what the call answers with.
    fn answer_read(&self, call: &Call, said: &str) -> Result<Self::Answer, String>;
}

/// Derives answering a call from sending it and reading what comes back.
#[ext(name = CallExt)]
pub impl<This, Call, Answer> This
where
    This: SendAlg<Call> + AnswerAlg<Call, Answer = Answer>,
{
    /// Sends the call and reads its answer: what the call answers with, or the failure the
    /// service states.
    ///
    /// # Errors
    ///
    /// Says why the call did not answer.
    fn answer(&self, call: &Call) -> Result<Answer, CallFailure> {
        let (status, said) = self.send_call(call).map_err(CallFailure::Unreachable)?;
        if !(200..300).contains(&status) {
            return Err(CallFailure::Refused { status, said });
        }
        self.answer_read(call, &said).map_err(CallFailure::Unreadable)
    }
}

/// Says why a call did not answer with what it asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallFailure {
    /// The service answered with a failure: its status, and what it said about why.
    Refused {
        /// The status.
        status: u16,
        /// What the service said.
        said: String,
    },
    /// The service could not be asked.
    Unreachable(String),
    /// The service answered with something that is not what the call answers with.
    Unreadable(String),
}
