# aluxweb-auth

`aluxweb-auth` separates two questions every protected operation asks: *who is this?* and *may they do it?* Each is one algebra, and [`AccessExt::access`] asks them in order.

## Algebras

```rust ignore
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
```

Every type is an associated type the implementation picks. Credentials can be a session token, a bot key, or a client certificate; a capability can be a role check, a membership, or an access list entry.

## Access

```rust ignore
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
) -> Result<Actor, AccessDenial<Denial>>;
```

[`AccessDenial`] tells the two failures apart: `Unauthenticated` (answer 401, sign in) and `Unauthorized(denial)` (answer 403, with the implementation's reason).

## Example

A term over the algebras: whoever the credentials name may act on every resource, or the first refusal.

```rust
use aluxweb_auth::{AccessDenial, AccessExt as _, AuthenticationAlg, AuthorizationAlg};
use alux_ext::ext;

/// Admits one actor to act on several resources.
#[ext(name = AccessAllExt)]
pub impl<This, Credentials, Actor, Capability, Resource, Denial> This
where
    This: AuthenticationAlg<Credentials = Credentials, Actor = Actor>
        + AuthorizationAlg<Actor = Actor, Capability = Capability, Resource = Resource, Denial = Denial>,
{
    /// Returns the actor the credentials name when they have the capability over every resource.
    fn access_all(
        &self,
        credentials: &Credentials,
        capability: &Capability,
        resources: &[Resource],
    ) -> Result<Actor, AccessDenial<Denial>> {
        let actor = self.authenticate(credentials).ok_or(AccessDenial::Unauthenticated)?;
        for resource in resources {
            self.authorize(&actor, capability, resource).map_err(AccessDenial::Unauthorized)?;
        }
        Ok(actor)
    }
}
```

## Laws

The laws of authentication and authorization are [`AccessLaws`], whose program is [`access_laws()`], checked by [`alux-laws-check`](https://docs.rs/alux-laws-check) over an [`Access`]: authentication grants nothing by itself, and access authenticates before it authorizes, refusing with authorization's own denial. The laws compile under the `laws` feature, which an interpreter enables in its `[dev-dependencies]`.
