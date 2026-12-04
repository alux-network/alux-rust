use crate::{PushAlg, PushServiceAlg, SubscribingExt as _, SubscriptionsAlg};
use alux_ext::ext;

/// Offers the push interpreter of an environment, when it delivers notifications at all.
pub trait HasPushAlg {
    /// Interprets subscriptions and deliveries.
    type Push;

    /// Returns the push interpreter, or `None` when delivery is not configured.
    fn push(&self) -> Option<Self::Push>;
}

/// Names why a subscription request is refused, in the interpreter's own refusal.
pub trait PushRefusalAlg {
    /// Explains a refused request.
    type Refusal;

    /// Refuses because this host delivers no push notifications.
    fn push_unavailable(&self) -> Self::Refusal;

    /// Refuses a subscription the push service may not deliver to.
    fn push_rejected(&self) -> Self::Refusal;

    /// Refuses a preview for a subscription the actor does not hold.
    fn push_not_subscribed(&self) -> Self::Refusal;
}

/// Identifies the recipient an authenticated actor subscribes and is notified as.
pub trait PushActorAlg {
    /// Describes who a request acts as.
    type Actor;
    /// Identifies who is notified.
    type Recipient;
    /// Explains why the actor may not hold subscriptions.
    type Refusal;

    /// Returns the actor's recipient.
    ///
    /// # Errors
    ///
    /// Returns why the actor may not hold subscriptions.
    fn push_recipient(&self, actor: &Self::Actor) -> Result<Self::Recipient, Self::Refusal>;
}

/// Remembers whether each recipient wants push notifications, independently of any one device.
pub trait PushPreferenceAlg {
    /// Identifies whose choice it is.
    type Recipient;

    /// Tells whether the recipient wants push notifications.
    fn push_preference(&self, recipient: &Self::Recipient) -> bool;
    /// Keeps the recipient's choice.
    fn push_preference_keep(&mut self, recipient: &Self::Recipient, enabled: bool);
}

/// Releases a subscription from whichever recipient holds it, since a device serves one recipient at a time.
pub trait SubscriptionReleaseAlg {
    /// Identifies one device's subscription.
    type Subscription;

    /// Forgets the subscription for any recipient holding it.
    fn subscription_release(&mut self, subscription: &Self::Subscription);
}

/// Derives how an authenticated actor's own choice decides whether a device notifies them, so each
/// device notifies only the actor using it, and only when that actor wants notifications.
#[ext(name = PushPreferenceOperationsExt, defunc)]
pub impl<This, Push, Actor, Recipient, Subscription, Refusal> This
where
    This: HasPushAlg<Push = Push>
        + PushActorAlg<Actor = Actor, Recipient = Recipient, Refusal = Refusal>
        + PushRefusalAlg<Refusal = Refusal>,
    Push: SubscriptionsAlg<Recipient = Recipient, Subscription = Subscription>
        + PushPreferenceAlg<Recipient = Recipient>
        + SubscriptionReleaseAlg<Subscription = Subscription>,
    Subscription: Send,
    Actor: Send,
{
    /// Tells whether the actor wants push notifications, or `false` when push is unavailable.
    ///
    /// # Errors
    ///
    /// Refuses when the actor may not hold subscriptions.
    fn push_preference_read(&self, actor: Actor) -> Result<bool, Refusal> {
        let recipient = self.push_recipient(&actor)?;
        Ok(self.push().is_some_and(|push| push.push_preference(&recipient)))
    }

    /// Turns the actor's notifications on and makes this device notify them.
    ///
    /// # Errors
    ///
    /// Refuses when the actor may not hold subscriptions, push is unavailable, or the push service rejects the subscription.
    fn push_enable(&self, subscription: Subscription, actor: Actor) -> Result<(), Refusal> {
        let recipient = self.push_recipient(&actor)?;
        let mut push = self.push().ok_or_else(|| self.push_unavailable())?;
        push.subscription_register(&recipient, subscription).map_err(|_| self.push_rejected())?;
        push.push_preference_keep(&recipient, true);
        Ok(())
    }

    /// Turns the actor's notifications off and forgets this device for them.
    ///
    /// # Errors
    ///
    /// Refuses when the actor may not hold subscriptions.
    fn push_disable(&self, subscription: Subscription, actor: Actor) -> Result<(), Refusal> {
        let recipient = self.push_recipient(&actor)?;
        if let Some(mut push) = self.push() {
            push.subscription_forget(&recipient, &subscription);
            push.push_preference_keep(&recipient, false);
        }
        Ok(())
    }

    /// Stops this device notifying anyone, for an actor who uses it without wanting notifications.
    ///
    /// # Errors
    ///
    /// Refuses when the actor may not hold subscriptions.
    fn push_release(&self, subscription: Subscription, actor: Actor) -> Result<(), Refusal> {
        self.push_recipient(&actor)?;
        if let Some(mut push) = self.push() {
            push.subscription_release(&subscription);
        }
        Ok(())
    }
}

/// Derives what an authenticated actor does with their own push subscriptions.
#[ext(name = PushSubscriptionOperationsExt, defunc)]
pub impl<This, Push, Actor, Recipient, Subscription, Key, Refusal> This
where
    This: HasPushAlg<Push = Push>
        + PushActorAlg<Actor = Actor, Recipient = Recipient, Refusal = Refusal>
        + PushRefusalAlg<Refusal = Refusal>,
    Push: PushServiceAlg<Key = Key>
        + SubscriptionsAlg<Recipient = Recipient, Subscription = Subscription>
        + PushAlg<Recipient = Recipient, Subscription = Subscription>,
    Subscription: PartialEq + Send,
    Actor: Send,
    Key: Default,
{
    /// Returns the public key browsers subscribe with, or the empty key when push is unavailable.
    fn push_key(&self) -> Key {
        self.push().and_then(|push| push.push_service_key()).unwrap_or_default()
    }

    /// Registers a device for the actor.
    ///
    /// # Errors
    ///
    /// Refuses when the actor may not hold subscriptions, push is unavailable, or the push service rejects the subscription.
    fn push_register(&self, subscription: Subscription, actor: Actor) -> Result<(), Refusal> {
        let recipient = self.push_recipient(&actor)?;
        let mut push = self.push().ok_or_else(|| self.push_unavailable())?;
        push.subscription_register(&recipient, subscription).map_err(|_| self.push_rejected())
    }

    /// Forgets only the actor's matching subscription.
    ///
    /// # Errors
    ///
    /// Refuses when the actor may not hold subscriptions.
    fn push_forget(&self, subscription: Subscription, actor: Actor) -> Result<(), Refusal> {
        let recipient = self.push_recipient(&actor)?;
        if let Some(mut push) = self.push() {
            push.subscription_forget(&recipient, &subscription);
        }
        Ok(())
    }

    /// Sends a preview to one of the actor's own subscriptions.
    ///
    /// # Errors
    ///
    /// Refuses when the actor may not hold subscriptions, push is unavailable, or the subscription is not the actor's.
    fn push_test(&self, subscription: Subscription, actor: Actor) -> Result<(), Refusal> {
        let recipient = self.push_recipient(&actor)?;
        let mut push = self.push().ok_or_else(|| self.push_unavailable())?;
        push.test_subscription(&recipient, &subscription).map_err(|_| self.push_not_subscribed())
    }
}
