use crate::{AccessDenial, AccessExt, AuthenticationAlg, AuthorizationAlg};
use alux_ext::ext;
use alux_laws::laws;
use anyhow::{Result, bail, ensure};
use core::fmt::Debug;

/// What an access law is asked about: credentials that authenticate someone, credentials that
/// name nobody, a capability and resource they are granted, and one they are not.
#[derive(Clone, Debug)]
pub struct Access<Credentials, Capability, Resource> {
    /// Credentials that authenticate someone.
    pub credentials: Credentials,
    /// Credentials that authenticate nobody.
    pub forged: Credentials,
    /// A capability on a resource the authenticated actor is granted.
    pub granted: (Capability, Resource),
    /// A capability on a resource the authenticated actor is not granted.
    pub ungranted: (Capability, Resource),
}

/// What every interpreter of authentication and authorization must do, over the [`Access`] it is
/// asked about.
#[ext(name = AccessLaws, defunc(via = laws))]
pub impl<This, Credentials, Actor, Capability, Resource, Denial> This
where
    This: AuthenticationAlg<Credentials = Credentials, Actor = Actor>
        + AuthorizationAlg<Actor = Actor, Capability = Capability, Resource = Resource, Denial = Denial>,
    Actor: PartialEq + Debug,
    Denial: PartialEq + Debug,
{
    /// Authenticating someone grants them only what they are authorized for.
    fn authentication_does_not_imply_authorization(
        &self,
        access: &Access<Credentials, Capability, Resource>,
    ) -> Result<()> {
        let Access { credentials, granted, ungranted, .. } = access;
        let Some(actor) = self.authenticate(credentials) else {
            bail!("the credentials did not authenticate anyone");
        };
        ensure!(self.authorize(&actor, &granted.0, &granted.1).is_ok(), "authentication did not permit authorization");
        ensure!(
            self.authorize(&actor, &ungranted.0, &ungranted.1).is_err(),
            "authentication authorized an ungranted capability"
        );
        Ok(())
    }

    /// Access is the authenticated actor authorized, refused as unauthenticated for
    /// credentials naming nobody before anything is authorized, and refused with authorization's
    /// own denial otherwise.
    fn access_authenticates_before_authorizing(
        &self,
        access: &Access<Credentials, Capability, Resource>,
    ) -> Result<()> {
        let Access { credentials, forged, granted, ungranted } = access;
        let Some(actor) = self.authenticate(credentials) else {
            bail!("the credentials did not authenticate anyone");
        };
        ensure!(self.authenticate(forged).is_none(), "the forged credentials authenticated someone");
        ensure!(self.access(credentials, &granted.0, &granted.1) == Ok(actor), "access refused authorized access");
        ensure!(
            self.access(forged, &granted.0, &granted.1) == Err(AccessDenial::Unauthenticated),
            "access authorized an unauthenticated credential"
        );
        let Some(actor) = self.authenticate(credentials) else { bail!("authentication changed") };
        let Err(denial) = self.authorize(&actor, &ungranted.0, &ungranted.1) else {
            bail!("the ungranted capability was authorized");
        };
        ensure!(
            self.access(credentials, &ungranted.0, &ungranted.1) == Err(AccessDenial::Unauthorized(denial)),
            "access did not refuse with authorization's denial"
        );
        Ok(())
    }
}
