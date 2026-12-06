use crate::{HeadersAlg, IdentityExt};
use alux_ext::ext;
use aluxweb_encoding::PercentAlg;

/// Reads the facts that decide whether a request skips the gate, straight to the service.
pub trait PassThroughAlg {
    /// A request as it arrived.
    type Request;

    /// Tells whether the site the request reached is chosen to pass requests through.
    fn pass_through_chosen(&self, request: &Self::Request) -> bool;

    /// Tells whether the request is for the gate's own host, which never passes through.
    fn pass_through_own(&self, request: &Self::Request) -> bool;

    /// Tells whether the request reached a site served over HTTPS over plain HTTP.
    fn pass_through_plain(&self, request: &Self::Request) -> bool;

    /// Tells whether the address the request comes from is banned.
    fn pass_through_banned(&self, request: &Self::Request) -> bool;
}

/// Derives the pass-through decision.
#[ext(name = PassThroughExt)]
pub impl<This, Request> This
where
    This: PassThroughAlg<Request = Request> + HeadersAlg<Request = Request> + PercentAlg,
{
    /// Tells whether the request skips the gate: its site is chosen to pass through, it is not for
    /// the gate's own host, it did not arrive over plain HTTP, and its address is not banned. A
    /// passing request forgets whatever it states about who it acts as, since no one signed it in;
    /// any other is left for the gate untouched.
    fn passing_through(&self, request: &mut Request) -> bool {
        let passes = self.pass_through_chosen(request)
            && !self.pass_through_own(request)
            && !self.pass_through_plain(request)
            && !self.pass_through_banned(request);
        if passes {
            self.identity_forget(request);
        }
        passes
    }
}
