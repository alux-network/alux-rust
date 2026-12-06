use alux_ext::ext;
use aluxweb_encoding::PercentAlg;

/// Reads, sets, and removes a request's headers by name.
pub trait HeadersAlg {
    /// A request as it arrived.
    type Request;

    /// Returns the header's value, or `None` when the request has none, or one that is not text.
    fn header(&self, request: &Self::Request, name: &str) -> Option<String>;

    /// Sets the header to the value, replacing any the request had.
    fn header_set(&self, request: &mut Self::Request, name: &str, value: String);

    /// Removes the header, keeping the rest of the request.
    fn header_remove(&self, request: &mut Self::Request, name: &str);
}

/// Derives who a forwarded request says it acts as. Only the gate states it: [`USER_ID_HEADER`]
/// carries the person's stable identity, and [`USER_NAME_HEADER`] their display name as UTF-8,
/// percent-encoded since a header carries only ASCII.
#[ext(name = IdentityExt)]
pub impl<This, Request> This
where
    This: HeadersAlg<Request = Request> + PercentAlg,
{
    /// Tells whether the request states who it acts as, in either header.
    fn identity_stated(&self, request: &Request) -> bool {
        IDENTITY_HEADERS.iter().any(|name| self.header(request, name).is_some())
    }

    /// Removes whatever the request states about who it acts as.
    fn identity_forget(&self, request: &mut Request) {
        for name in IDENTITY_HEADERS {
            self.header_remove(request, name);
        }
    }

    /// States who the request acts as, in place of whatever it stated.
    fn identity_state(&self, request: &mut Request, user: &User) {
        self.identity_forget(request);
        self.header_set(request, USER_ID_HEADER, user.id.clone());
        self.header_set(request, USER_NAME_HEADER, self.percent_encode(user.name.as_bytes()));
    }

    /// Reads who the request acts as, as the service the gate forwards to does; `None` when it
    /// states no identity.
    fn identity_read(&self, request: &Request) -> Option<User> {
        let id = self.header(request, USER_ID_HEADER)?;
        let name = self.header(request, USER_NAME_HEADER).unwrap_or_default();
        Some(User { id, name: String::from_utf8_lossy(&self.percent_decode(&name)).into_owned() })
    }
}

/// Names the header in which the gate states the person's stable identity.
pub const USER_ID_HEADER: &str = "x-user-id";
/// Names the header in which the gate states the person's display name, percent-encoded.
pub const USER_NAME_HEADER: &str = "x-user-name";
/// Names every header that states who a request acts as.
pub const IDENTITY_HEADERS: [&str; 2] = [USER_ID_HEADER, USER_NAME_HEADER];

/// Says who a forwarded request acts as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    /// The person's stable identity.
    pub id: String,
    /// The person's display name.
    pub name: String,
}
