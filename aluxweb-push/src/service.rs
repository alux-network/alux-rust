/// Observes whether a host offers push notifications, and the public key browsers subscribe with.
pub trait PushServiceAlg {
    /// Identifies the public key a browser subscribes with.
    type Key;

    /// Returns the public key browsers subscribe with, or `None` when push is unavailable.
    fn push_service_key(&self) -> Option<Self::Key>;
}
