# aluxweb-ratelimit

How often each key, such as a client address, may act. A key acts in a burst; once the burst is spent, each further action is refused with the seconds until the key may act again. One key's limit never holds back another.

| Algebra | Meaning |
| --- | --- |
| `RateLimitAlg` | `rate_take(key, now)`: takes one action for the key at an instant, or tells how many seconds it waits |

The spec fixes no policy: how many actions a burst holds and how fast they return belong to the interpreter's construction.

## Laws

Behind the `laws` feature, `RateLimitLaws` checks, for two keys that have not acted, a burst size and an instant:

| Law | Meaning |
| --- | --- |
| `rate_limit_burst_then_wait` | The burst passes, the next action waits at least a second, and a refused action takes nothing |
| `rate_limit_keys_apart` | Spending one key's burst holds back no other key |
| `rate_limit_wait_ends` | After the stated wait the key acts again |

## Interpreters

| Crate | Representation |
| --- | --- |
| `aluxweb-ratelimit-memory` | A token bucket per key, in memory, forgetting keys whose bucket is full again |
