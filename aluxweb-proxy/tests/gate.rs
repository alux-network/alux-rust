//! Holds two plain gates to the laws: one over requests in text, where Ada may use
//! `chat.example` and nothing else and `gone.example` is served nowhere, and one over numbers.

use alux_laws_check::SubjectLawsExt as _;
use aluxweb_auth::{AuthenticationAlg, AuthorizationAlg};
use aluxweb_proxy::{
    AnswerAlg, ArrivalAlg, ForwardAlg, FromAnotherSite, Onward, OwnSurface, Remade, SignedInSurface, Unserved,
    gate_laws,
};

#[derive(Debug)]
struct Request {
    site: &'static str,
    path: &'static str,
    token: Option<&'static str>,
    navigates: bool,
    cross_site: bool,
}

fn request(site: &'static str, path: &'static str, token: Option<&'static str>, navigates: bool) -> Request {
    Request { site, path, token, navigates, cross_site: false }
}

struct Text;

impl ArrivalAlg for Text {
    type Request = Request;
    type Credentials = Option<&'static str>;
    type Capability = ();
    type Resource = &'static str;

    fn arrival_served(&self, request: &Request) -> bool {
        request.site != "gone.example"
    }

    fn arrival_own(&self, request: &Request) -> bool {
        request.path.starts_with("/signin")
    }

    fn arrival_own_signed_in(&self, request: &Request) -> bool {
        request.path.starts_with("/__session")
    }

    fn arrival_credentials(&self, request: &Request) -> Option<&'static str> {
        request.token
    }

    fn arrival_capability(&self, _: &Request) {}

    fn arrival_resource(&self, request: &Request) -> &'static str {
        request.site
    }

    fn arrival_navigates(&self, request: &Request) -> bool {
        request.navigates
    }

    fn arrival_cross_site(&self, request: &Request) -> bool {
        request.cross_site
    }
}

impl AuthenticationAlg for Text {
    type Credentials = Option<&'static str>;
    type Actor = &'static str;

    fn authenticate(&self, token: &Self::Credentials) -> Option<&'static str> {
        (*token == Some("ada's")).then_some("ada")
    }
}

impl AuthorizationAlg for Text {
    type Actor = &'static str;
    type Capability = ();
    type Resource = &'static str;
    type Denial = &'static str;

    fn authorize(&self, actor: &&'static str, (): &(), site: &&'static str) -> Result<(), &'static str> {
        if (*actor, *site) == ("ada", "chat.example") { Ok(()) } else { Err("not a member of this site") }
    }
}

impl AnswerAlg for Text {
    type Request = Request;
    type Response = String;
    type Denial = &'static str;

    fn answer_unserved(&self) -> String {
        "nothing here".to_owned()
    }

    async fn answer_own(&self, request: Request) -> String {
        format!("own {}", request.path)
    }

    fn answer_to_signin(&self, request: &Request) -> String {
        format!("to sign in, then {}", request.path)
    }

    fn answer_refused(&self) -> String {
        "refused".to_owned()
    }

    fn answer_forbidden(&self, request: &Request, denial: &'static str) -> String {
        format!("forbidden at {}: {denial}", request.site)
    }

    fn answer_cross_site(&self) -> String {
        "cross-site".to_owned()
    }
}

impl ForwardAlg for Text {
    type Request = Request;
    type Actor = &'static str;
    type Response = String;

    async fn forward(&self, request: Request, actor: &'static str) -> String {
        format!("{} as {actor}", request.path)
    }
}

/// Requests as numbers: a site (0 served nowhere), a path (1 the gate's own, 2 its signed-in
/// surface, anything else forwarded), a token (an odd one names its half), and whether a person
/// navigates; whoever a token names may use the sites up to their own number; answers are codes.
#[derive(Clone, Copy, Debug)]
struct Numbered(u8, u8, u16, bool, bool);

struct Numbers;

impl ArrivalAlg for Numbers {
    type Request = Numbered;
    type Credentials = u16;
    type Capability = u8;
    type Resource = u8;

    fn arrival_served(&self, request: &Numbered) -> bool {
        request.0 != 0
    }

    fn arrival_own(&self, request: &Numbered) -> bool {
        request.1 == 1
    }

    fn arrival_own_signed_in(&self, request: &Numbered) -> bool {
        request.1 == 2
    }

    fn arrival_credentials(&self, request: &Numbered) -> u16 {
        request.2
    }

    fn arrival_capability(&self, request: &Numbered) -> u8 {
        request.1
    }

    fn arrival_resource(&self, request: &Numbered) -> u8 {
        request.0
    }

    fn arrival_navigates(&self, request: &Numbered) -> bool {
        request.3
    }

    fn arrival_cross_site(&self, request: &Numbered) -> bool {
        request.4
    }
}

impl AuthenticationAlg for Numbers {
    type Credentials = u16;
    type Actor = u16;

    fn authenticate(&self, token: &u16) -> Option<u16> {
        (!token.is_multiple_of(2)).then_some(token / 2)
    }
}

impl AuthorizationAlg for Numbers {
    type Actor = u16;
    type Capability = u8;
    type Resource = u8;
    type Denial = u8;

    fn authorize(&self, actor: &u16, _: &u8, site: &u8) -> Result<(), u8> {
        if u16::from(*site) <= *actor { Ok(()) } else { Err(*site) }
    }
}

impl AnswerAlg for Numbers {
    type Request = Numbered;
    type Response = (u16, u16);
    type Denial = u8;

    fn answer_unserved(&self) -> (u16, u16) {
        (404, 0)
    }

    async fn answer_own(&self, request: Numbered) -> (u16, u16) {
        (200, u16::from(request.1))
    }

    fn answer_to_signin(&self, request: &Numbered) -> (u16, u16) {
        (303, u16::from(request.0))
    }

    fn answer_refused(&self) -> (u16, u16) {
        (401, 0)
    }

    fn answer_forbidden(&self, _: &Numbered, denial: u8) -> (u16, u16) {
        (403, u16::from(denial))
    }

    fn answer_cross_site(&self) -> (u16, u16) {
        (403, 0)
    }
}

impl ForwardAlg for Numbers {
    type Request = Numbered;
    type Actor = u16;
    type Response = (u16, u16);

    async fn forward(&self, _: Numbered, actor: u16) -> (u16, u16) {
        (200, 1000 + actor)
    }
}

#[test]
fn text_obeys_the_gate_laws() {
    (|| Text)
        .check()
        .input(Remade(|| request("chat.example", "/signin", None, true)))
        .input(Remade(|| request("chat.example", "/api/rooms", Some("ada's"), false)))
        .input(Remade(|| request("admin.example", "/api/users", Some("ada's"), false)))
        .input(Remade(|| request("chat.example", "/", Some("guessed"), true)))
        .input(Remade(|| request("gone.example", "/signin", None, true)))
        .input(Unserved(request("gone.example", "/signin", None, true)))
        .input(Unserved(request("gone.example", "/api/rooms", Some("ada's"), false)))
        .input(Unserved(Request { cross_site: true, ..request("gone.example", "/signin/link", None, false) }))
        .input(FromAnotherSite(Request { cross_site: true, ..request("chat.example", "/signin/link", None, false) }))
        .input(FromAnotherSite(Request {
            cross_site: true,
            ..request("chat.example", "/api/rooms", Some("ada's"), false)
        }))
        .input(OwnSurface(request("chat.example", "/signin", None, true)))
        .input(SignedInSurface(request("chat.example", "/__session", Some("ada's"), true)))
        .input(SignedInSurface(request("admin.example", "/__session", Some("ada's"), true)))
        .input(SignedInSurface(request("chat.example", "/__session", None, true)))
        .input(SignedInSurface(request("chat.example", "/__session", Some("guessed"), false)))
        .input(Onward(request("chat.example", "/api/rooms", Some("ada's"), false)))
        .input(Onward(request("admin.example", "/api/users", Some("ada's"), false)))
        .input(Onward(request("admin.example", "/", None, true)))
        .input(Onward(request("chat.example", "/api/rooms", None, false)))
        .obeys(gate_laws());
}

#[test]
fn numbers_obey_the_gate_laws() {
    (|| Numbers)
        .check()
        .input(Remade(|| Numbered(3, 1, 0, true, false)))
        .input(Remade(|| Numbered(3, 5, 9, false, false)))
        .input(Remade(|| Numbered(7, 5, 9, false, false)))
        .input(Remade(|| Numbered(7, 5, 8, false, false)))
        .input(Unserved(Numbered(0, 1, 9, true, true)))
        .input(FromAnotherSite(Numbered(3, 5, 9, false, true)))
        .input(OwnSurface(Numbered(3, 1, 4, false, false)))
        .input(SignedInSurface(Numbered(9, 2, 3, false, false)))
        .input(SignedInSurface(Numbered(1, 2, 2, true, false)))
        .input(Onward(Numbered(3, 5, 9, false, false)))
        .input(Onward(Numbered(7, 5, 9, false, false)))
        .input(Onward(Numbered(7, 5, 8, true, false)))
        .obeys(gate_laws());
}
