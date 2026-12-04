use crate::AuthenticationAlg;
use alux_ext::ext;

/// Explains whether credentials failed to authenticate or their actor lacked authorization.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessDenial<Denial> {
    /// Says the presented credentials authenticate no actor.
    Unauthenticated,
    /// Carries the host's reason the authenticated actor lacks authorization.
    Unauthorized(Denial),
}

/// Decides whether an authenticated actor has a capability over a resource.
///
/// A capability and resource are deliberately carriers of the host. This lets a group chat express
/// room membership and roles, while another interpretation may use object ownership or grants.
pub trait AuthorizationAlg {
    /// Identifies an authenticated actor.
    type Actor;
    /// Names the operation the actor asks to perform.
    type Capability;
    /// Identifies what the operation is about.
    type Resource;
    /// Explains why authorization was refused.
    type Denial;

    /// Refuses unless the actor has the capability over the resource.
    ///
    /// # Errors
    ///
    /// Returns the host's denial when the actor lacks the capability over the resource.
    fn authorize(
        &self,
        actor: &Self::Actor,
        capability: &Self::Capability,
        resource: &Self::Resource,
    ) -> Result<(), Self::Denial>;
}

/// Derives authorization for an actor identified by presented credentials.
#[ext(name = AccessExt)]
pub impl<This, Actor, Credentials, Capability, Resource, Denial> This
where
    This: AuthenticationAlg<Actor = Actor, Credentials = Credentials>
        + AuthorizationAlg<Actor = Actor, Capability = Capability, Resource = Resource, Denial = Denial>,
{
    /// Returns the authenticated actor after authorizing its capability over the resource.
    ///
    /// # Errors
    ///
    /// Returns [`AccessDenial::Unauthenticated`] when the credentials identify no actor, or
    /// [`AccessDenial::Unauthorized`] when that actor lacks the capability.
    fn access(
        &self,
        credentials: &Credentials,
        capability: &Capability,
        resource: &Resource,
    ) -> Result<Actor, AccessDenial<Denial>> {
        let actor = self.authenticate(credentials).ok_or(AccessDenial::Unauthenticated)?;
        self.authorize(&actor, capability, resource).map_err(AccessDenial::Unauthorized)?;
        Ok(actor)
    }
}
