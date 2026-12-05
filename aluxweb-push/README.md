# aluxweb-push

`aluxweb-push` states what push notifications mean, apart from any push service: a recipient holds subscriptions, one for each device that asked to be notified, and a notification reaches every subscription the recipient holds when it is sent. What a notification is, and who is notified of what, is the application's; this crate only carries it.

| Algebra | Meaning |
| --- | --- |
| [`SubscriptionsAlg`] | The subscriptions a recipient is notified on: registering one once, refusing a push service the application may not deliver to, forgetting one |
| [`PushAlg`] | Notifying a recipient on every subscription, taking a notification back once it is no longer news, or testing one; a consequence the interpreter carries out after the turn that requests it |
| [`PushServiceAlg`] | Whether a host offers push notifications, and the public key browsers subscribe with when it does |
| [`PushPreferenceAlg`] | Whether a recipient wants push notifications, apart from any one device |
| [`PushKindsAlg`] | Which kinds of notification each recipient hears; a kind is heard until turned off |
| [`SubscriptionReleaseAlg`] | Releasing a subscription from whichever recipient holds it, since a device serves one recipient at a time |
| [`HasPushAlg`] | The push interpreter of an environment, when it delivers notifications at all |
| [`PushActorAlg`] | The recipient an authenticated actor subscribes and is notified as |
| [`PushRefusalAlg`] | Why a subscription request is refused, in the interpreter's own refusal |

| Extension | Meaning |
| --- | --- |
| [`SubscribingExt`] | Testing only one's own subscription; forgetting all of a recipient's subscriptions |
| [`DeliveredExt`] | Forgetting a subscription its push service says is gone, and keeping one that was delivered or failed |
| [`PushSubscriptionOperationsExt`] | What an authenticated actor does with their own subscriptions: reading the service key, registering, forgetting, and testing |
| [`PushPreferenceOperationsExt`] | How the actor's own choice decides whether a device notifies them: turning notifications on or off keeps the choice, and a device used without wanting notifications is released, so each device notifies only the account using it |

[`Delivery`] says what became of a notification sent to one subscription. [`Pushed`] records a request to [`PushAlg`] as data, so an application that keeps its consequences in one list wraps it in its own.

A term over the algebras: a new device subscribes and is sent a test, or is refused.

```rust
use alux_ext::ext;
use aluxweb_push::{PushAlg, Rejected, SubscribingExt as _, SubscriptionsAlg};

/// Subscribes a device and shows it works.
#[ext(name = WelcomeExt)]
pub impl<This, Recipient, Subscription> This
where
    This: SubscriptionsAlg<Recipient = Recipient, Subscription = Subscription>
        + PushAlg<Recipient = Recipient, Subscription = Subscription>,
    Subscription: Clone + PartialEq,
{
    /// Registers the device for the recipient and sends it a test notification.
    fn welcome(&mut self, recipient: &Recipient, subscription: Subscription) -> Result<(), Rejected> {
        self.subscription_register(recipient, subscription.clone())?;
        self.test_subscription(recipient, &subscription).map_err(|_| Rejected)
    }
}
```

## Laws

[`push_laws()`] ([`PushLaws`]) states what every interpreter does, checked by [`alux-laws-check`](https://docs.rs/alux-laws-check). An interpreter answers [`PushSamplesAlg`] with recipients and subscriptions it holds, and [`PushedAlg`] with the pushes it was asked for. The laws compile under the `laws` feature, which an interpreter enables in its `[dev-dependencies]`.

| Law | Meaning |
| --- | --- |
| `subscriptions_are_kept_once` | A recipient holds each subscription once, in registration order, until it is forgotten |
| `only_own_subscriptions_are_tested` | A recipient tests only their own subscription, and testing pushes to it alone |
| `gone_subscriptions_are_forgotten` | A delivery its push service says is gone forgets that subscription alone; one delivered or failed keeps it |
