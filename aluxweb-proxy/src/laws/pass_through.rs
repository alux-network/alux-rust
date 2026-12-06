use crate::{HeadersAlg, IdentityExt, PassThroughAlg, PassThroughExt};
use alux_ext::ext;
use alux_laws::laws;
use aluxweb_encoding::PercentAlg;
use anyhow::{Result, bail, ensure};
use core::fmt::Debug;

/// What passing a request through the gate must do, over any interpreter of its facts and headers.
#[ext(name = PassThroughLaws, defunc(via = laws))]
pub impl<This, Request> This
where
    This: PassThroughAlg<Request = Request> + HeadersAlg<Request = Request> + PercentAlg,
    Request: PartialEq + Debug,
{
    /// A request passing through states no identity, since no one signed it in.
    fn passing_through_states_no_identity(&self, PassingThrough(request): &PassingThrough<Request>) -> Result<()> {
        let mut request = request();
        ensure!(self.passing_through(&mut request), "the request did not pass through");
        ensure!(!self.identity_stated(&request), "a request passing through still states an identity");
        Ok(())
    }

    /// A request left for the gate is untouched.
    fn a_gated_request_is_untouched(&self, Gated(request): &Gated<Request>) -> Result<()> {
        let mut passed = request();
        if self.passing_through(&mut passed) {
            bail!("the request passed through");
        }
        ensure!(passed == request(), "a request left for the gate was changed");
        Ok(())
    }
}

/// A request chosen to pass through the gate, whatever it states about who it acts as.
#[derive(Clone, Copy, Debug)]
pub struct PassingThrough<Request>(pub fn() -> Request);

/// A request not passing through the gate.
#[derive(Clone, Copy, Debug)]
pub struct Gated<Request>(pub fn() -> Request);
