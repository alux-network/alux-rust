//! Holds token buckets and a fixed-window model to the rate-limit laws.

use alux_laws_check::SubjectLawsExt as _;
use aluxweb_ratelimit::{RateCase, RateLimitAlg, rate_limit_laws};
use aluxweb_ratelimit_memory::TokenBuckets;
use std::collections::HashMap;

/// Interprets a rate limit as a fixed window per key: `burst` actions in each `window` milliseconds.
struct FixedWindows {
    burst: u32,
    window: u64,
    counts: HashMap<u8, (u64, u32)>,
}

impl RateLimitAlg for FixedWindows {
    type Key = u8;

    fn rate_take(&mut self, key: &u8, now: u64) -> Option<u64> {
        let start = now - now % self.window;
        let (opened, count) = self.counts.entry(*key).or_insert((start, 0));
        if *opened != start {
            (*opened, *count) = (start, 0);
        }
        if *count < self.burst {
            *count += 1;
            return None;
        }
        Some((start + self.window - now).div_ceil(1000))
    }
}

const INSTANTS: [u64; 4] = [0, 1, 59_999, 1_764_000_000_123];

/// Lists the cases for the burst, over every instant.
fn cases<Key: Clone>(key: Key, other: Key, burst: u32) -> Vec<RateCase<Key>> {
    INSTANTS.map(|now| RateCase { key: key.clone(), other: other.clone(), burst, now }).to_vec()
}

#[test]
fn token_buckets_obey_the_rate_limit_laws() {
    for (per_minute, burst) in [(1, 1), (10, 10), (60, 5), (6000, 3)] {
        (move || TokenBuckets::<String>::new(per_minute, burst))
            .check()
            .inputs(move || cases("203.0.113.7".to_owned(), "198.51.100.4".to_owned(), burst))
            .obeys(rate_limit_laws());
    }
}

#[test]
fn fixed_windows_obey_the_rate_limit_laws() {
    for (burst, window) in [(1, 1_000), (10, 60_000), (3, 3_600_000)] {
        (move || FixedWindows { burst, window, counts: HashMap::new() })
            .check()
            .inputs(move || cases(1u8, 2u8, burst))
            .obeys(rate_limit_laws());
    }
}

/// Interprets a rate limit that never limits, which the laws must catch.
struct Unlimited;

impl RateLimitAlg for Unlimited {
    type Key = u8;

    fn rate_take(&mut self, _: &u8, _: u64) -> Option<u64> {
        None
    }
}

#[test]
fn a_limit_that_never_limits_is_caught() {
    (|| Unlimited).check().inputs(|| cases(1u8, 2u8, 3)).caught_by(rate_limit_laws());
}

#[test]
fn token_buckets_forget_keys_that_refilled() {
    let mut buckets = TokenBuckets::new(60, 2);
    for key in 0..1000u32 {
        buckets.rate_take(&key, 0);
    }
    buckets.rate_take(&0, 120_000);
    assert_eq!(buckets.held(), 1, "only the key that just acted is held");
}
