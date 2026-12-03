/// Resolves presented credentials to the actor they authenticate, if any.
///
/// Authentication establishes only who presented valid evidence. It does not say what that actor
/// may do; [`AuthorizationAlg`](crate::AuthorizationAlg) answers that separate question.
pub trait AuthenticationAlg {
    /// Holds evidence presented by an actor.
    type Credentials;
    /// Identifies an authenticated actor.
    type Actor;

    /// Returns the actor the credentials authenticate, or nothing when they authenticate none.
    fn authenticate(&self, credentials: &Self::Credentials) -> Option<Self::Actor>;
}
