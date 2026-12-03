//! Holds two plain interpreters of access to the laws: one over text, one over numbers.

use alux_laws_check::SubjectLawsExt as _;
use aluxweb_auth::{Access, access_laws};
use aluxweb_auth::{AuthenticationAlg, AuthorizationAlg};

/// Authenticates `credential:ada` as `actor:ada`, who may post in `room:all-talk` and nothing else.
struct Text;

impl AuthenticationAlg for Text {
    type Credentials = &'static str;
    type Actor = &'static str;

    fn authenticate(&self, credentials: &&'static str) -> Option<&'static str> {
        (*credentials == "credential:ada").then_some("actor:ada")
    }
}

impl AuthorizationAlg for Text {
    type Actor = &'static str;
    type Capability = &'static str;
    type Resource = &'static str;
    type Denial = ();

    fn authorize(&self, actor: &&'static str, capability: &&'static str, resource: &&'static str) -> Result<(), ()> {
        (*actor == "actor:ada" && *capability == "message:post" && *resource == "room:all-talk").then_some(()).ok_or(())
    }
}

/// Authenticates every even token as half of it, each actor holding the capabilities below their
/// own number over every resource, and refusing with the capability asked.
struct Numbers;

impl AuthenticationAlg for Numbers {
    type Credentials = u32;
    type Actor = u32;

    fn authenticate(&self, token: &u32) -> Option<u32> {
        token.is_multiple_of(2).then_some(token / 2)
    }
}

impl AuthorizationAlg for Numbers {
    type Actor = u32;
    type Capability = u32;
    type Resource = u8;
    type Denial = u32;

    fn authorize(&self, actor: &u32, capability: &u32, _: &u8) -> Result<(), u32> {
        if capability < actor { Ok(()) } else { Err(*capability) }
    }
}

#[test]
fn text_obeys_the_access_laws() {
    let access = Access {
        credentials: "credential:ada",
        forged: "not-a-credential",
        granted: ("message:post", "room:all-talk"),
        ungranted: ("room:remove", "room:all-talk"),
    };
    (|| Text).check().input(access).obeys(access_laws());
}

#[test]
fn numbers_obey_the_access_laws() {
    let access: Access<u32, u32, u8> = Access { credentials: 8, forged: 7, granted: (1, 2), ungranted: (9, 2) };
    let other: Access<u32, u32, u8> = Access { credentials: 8, forged: 7, granted: (3, 0), ungranted: (4, 0) };
    (|| Numbers).check().input(access).input(other).obeys(access_laws());
}
