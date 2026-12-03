use crate::{Crypto, Subscription};
use aluxweb_encoding::Base64Alg as _;
use url::Url;

/// Names the hosts of the browser push services a subscription may be delivered through: the
/// services of Chrome, Firefox, Safari, and Edge.
pub const PUSH_SERVICE_HOSTS: &[&str] = &[
    "jmt17.google.com",
    "fcm.googleapis.com",
    "updates.push.services.mozilla.com",
    "web.push.apple.com",
    "notify.windows.com",
];

impl Subscription {
    /// Tells whether the endpoint is an `https` URL on one of the hosts, or a subdomain of one,
    /// with no credentials or fragment, and the keys are a P-256 point and a 16-byte secret.
    pub fn permitted(&self, hosts: &[&str]) -> bool {
        let Ok(url) = Url::parse(&self.endpoint) else { return false };
        url.scheme() == "https"
            && url.port_or_known_default() == Some(443)
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
            && url.host_str().is_some_and(|host| {
                hosts.iter().any(|allowed| host == *allowed || host.ends_with(&format!(".{allowed}")))
            })
            && Crypto.base64url_read(&self.p256dh).is_some_and(|key| key.len() == 65 && key[0] == 4)
            && Crypto.base64url_read(&self.auth).is_some_and(|key| key.len() == 16)
    }
}
