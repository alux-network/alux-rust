use crate::{Subscription, Vapid, encrypt};
use aluxweb_push::{Delivery, PushServiceAlg};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Sends notifications to browsers' push services over the Web Push protocol (RFC 8030), as the
/// server [`Vapid`] identifies, encrypted to each subscription (RFC 8291).
#[derive(Clone, Debug)]
pub struct WebPush {
    vapid: Vapid,
    agent: ureq::Agent,
}

impl WebPush {
    /// Sends as the server the key pair identifies.
    pub fn new(vapid: Vapid) -> Self {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(10)))
            .build();
        Self { vapid, agent: config.into() }
    }

    /// Returns who the server is to push services.
    pub fn vapid(&self) -> &Vapid {
        &self.vapid
    }

    /// Sends the payload to the subscription, for its push service to keep for at most `ttl`
    /// seconds while the browser cannot receive it. Blocks until the push service answers.
    pub fn send(&self, subscription: &Subscription, payload: &[u8], ttl: u32) -> Delivery<String> {
        let body = match encrypt(subscription, payload) {
            Ok(body) => body,
            Err(error) => return Delivery::Failed(format!("the subscription's keys are unusable: {error:?}")),
        };
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
        let Some(authorization) = self.vapid.authorization(&subscription.endpoint, now) else {
            return Delivery::Failed("the endpoint is not an absolute URL".to_owned());
        };
        let sent = self
            .agent
            .post(&subscription.endpoint)
            .header("Authorization", &authorization)
            .header("TTL", &ttl.to_string())
            .header("Content-Encoding", "aes128gcm")
            .header("Content-Type", "application/octet-stream")
            .send(body.as_slice());
        match sent {
            Ok(answer) if answer.status().is_success() => Delivery::Delivered,
            Ok(answer) if matches!(answer.status().as_u16(), 404 | 410) => Delivery::Gone,
            Ok(mut answer) => {
                // A push service says why it refused in the body, such as Apple's
                // `{"reason":"BadJwtToken"}`.
                let status = answer.status().as_u16();
                let reason = answer.body_mut().read_to_string().unwrap_or_default();
                Delivery::Failed(format!("the push service answered {status}: {}", reason.trim()))
            }
            Err(error) => Delivery::Failed(error.to_string()),
        }
    }
}

impl PushServiceAlg for WebPush {
    type Key = String;

    fn push_service_key(&self) -> Option<String> {
        Some(self.vapid.public_key())
    }
}
