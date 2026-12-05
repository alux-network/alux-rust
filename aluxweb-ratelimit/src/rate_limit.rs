/// Limits how often each key, such as an address, may act.
pub trait RateLimitAlg {
    /// Identifies who acts, such as a client address.
    type Key;

    /// Takes one action for the key at the instant, in milliseconds since the Unix epoch: none when
    /// the key has an action left, otherwise the seconds until it has one.
    fn rate_take(&mut self, key: &Self::Key, now: u64) -> Option<u64>;
}
