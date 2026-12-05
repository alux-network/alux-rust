use aluxweb_ratelimit::RateLimitAlg;
use std::collections::HashMap;
use std::hash::Hash;

/// Interprets a rate limit as a token bucket per key, held in memory: each key holds up to `burst`
/// actions and regains `per_minute` of them each minute. A key whose bucket is full again is
/// forgotten.
pub struct TokenBuckets<Key> {
    per_minute: u32,
    burst: u32,
    buckets: HashMap<Key, Bucket>,
}

/// Counts one action in parts: a key regains `per_minute` parts each millisecond, so a minute
/// regains `per_minute` whole actions with no rounding.
const ACTION: u64 = 60_000;

/// Holds a key's actions left as of an instant, in milliseconds since the Unix epoch, in parts of
/// one [`ACTION`].
struct Bucket {
    parts: u64,
    at: u64,
}

impl<Key> TokenBuckets<Key> {
    /// Opens empty buckets that allow `per_minute` actions a minute, in bursts of `burst`.
    pub fn new(per_minute: u32, burst: u32) -> Self {
        Self { per_minute: per_minute.max(1), burst: burst.max(1), buckets: HashMap::new() }
    }

    /// Counts the keys held in memory, those whose bucket is not full.
    pub fn held(&self) -> usize {
        self.buckets.len()
    }

    /// Tells how many parts of an action the bucket holds at the instant.
    fn refilled(&self, bucket: &Bucket, now: u64) -> u64 {
        let regained = now.saturating_sub(bucket.at).saturating_mul(u64::from(self.per_minute));
        bucket.parts.saturating_add(regained).min(self.full())
    }

    /// Tells how many parts a full bucket holds.
    fn full(&self) -> u64 {
        u64::from(self.burst) * ACTION
    }
}

impl<Key> RateLimitAlg for TokenBuckets<Key>
where
    Key: Clone + Eq + Hash,
{
    type Key = Key;

    fn rate_take(&mut self, key: &Key, now: u64) -> Option<u64> {
        let full = self.full();
        let buckets = std::mem::take(&mut self.buckets);
        self.buckets = buckets.into_iter().filter(|(_, bucket)| self.refilled(bucket, now) < full).collect();
        let parts = self.buckets.get(key).map_or(full, |bucket| self.refilled(bucket, now));
        if parts >= ACTION {
            self.buckets.insert(key.clone(), Bucket { parts: parts - ACTION, at: now });
            return None;
        }
        let missing_ms = (ACTION - parts).div_ceil(u64::from(self.per_minute));
        Some(missing_ms.div_ceil(1000).max(1))
    }
}
