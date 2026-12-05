use crate::RateLimitAlg;
use alux_ext::ext;
use alux_laws::laws;
use anyhow::{Result, bail, ensure};

/// What a rate-limit law is asked about: two keys that have not acted, the burst the interpreter
/// allows, and an instant in milliseconds since the Unix epoch.
#[derive(Clone, Debug)]
pub struct RateCase<Key> {
    /// The key that acts.
    pub key: Key,
    /// A key that has not acted and must stay unaffected.
    pub other: Key,
    /// How many actions the interpreter allows at once.
    pub burst: u32,
    /// When the actions happen.
    pub now: u64,
}

/// What every rate limit must do, over the [`RateCase`] it is asked about.
#[ext(name = RateLimitLaws, defunc(via = laws))]
pub impl<This, Key> This
where
    This: RateLimitAlg<Key = Key>,
{
    /// The burst passes, the next action waits at least a second, and a refused action takes
    /// nothing, so asking again at the same instant waits as long.
    fn rate_limit_burst_then_wait(&mut self, case: &RateCase<Key>) -> Result<()> {
        let RateCase { key, burst, now, .. } = case;
        ensure!(*burst > 0, "scenario requires a burst of at least one action");
        for action in 1..=*burst {
            ensure!(self.rate_take(key, *now).is_none(), "action {action} of the burst passes");
        }
        let Some(wait) = self.rate_take(key, *now) else {
            bail!("the action after the burst is limited");
        };
        ensure!(wait > 0, "a limited action waits at least a second");
        ensure!(self.rate_take(key, *now) == Some(wait), "a refused action takes nothing");
        Ok(())
    }

    /// Spending one key's burst holds back no other key.
    fn rate_limit_keys_apart(&mut self, case: &RateCase<Key>) -> Result<()> {
        let RateCase { key, other, burst, now } = case;
        for _ in 0..=*burst {
            self.rate_take(key, *now);
        }
        ensure!(self.rate_take(key, *now).is_some(), "scenario requires the first key's burst spent");
        ensure!(self.rate_take(other, *now).is_none(), "one key's limit holds back no other");
        Ok(())
    }

    /// After the stated wait the key acts again.
    fn rate_limit_wait_ends(&mut self, case: &RateCase<Key>) -> Result<()> {
        let RateCase { key, burst, now, .. } = case;
        for _ in 0..*burst {
            self.rate_take(key, *now);
        }
        let Some(wait) = self.rate_take(key, *now) else {
            bail!("the action after the burst is limited");
        };
        ensure!(self.rate_take(key, now + wait * 1000).is_none(), "after the wait the key acts again");
        Ok(())
    }
}
