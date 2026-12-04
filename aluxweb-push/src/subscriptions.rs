use crate::PushAlg;
use alux_ext::ext;

/// Keeps the subscriptions a recipient is notified on, one for each device that asked.
pub trait SubscriptionsAlg {
    /// Identifies who is notified.
    type Recipient;
    /// Identifies a device's push subscription.
    type Subscription;

    /// Subscribes the recipient; subscribing the same again keeps one subscription.
    ///
    /// # Errors
    ///
    /// Returns [`Rejected`] when the subscription's push service is not one the application may
    /// deliver to.
    fn subscription_register(
        &mut self,
        recipient: &Self::Recipient,
        subscription: Self::Subscription,
    ) -> Result<(), Rejected>;

    /// Forgets one of the recipient's subscriptions.
    fn subscription_forget(&mut self, recipient: &Self::Recipient, subscription: &Self::Subscription);

    /// Returns the recipient's subscriptions, in registration order.
    fn recipient_subscriptions(&self, recipient: &Self::Recipient) -> Vec<Self::Subscription>;
}

/// Derives what a recipient does with their own subscriptions.
#[ext(name = SubscribingExt)]
pub impl<This, Recipient, Subscription> This
where
    This: SubscriptionsAlg<Recipient = Recipient, Subscription = Subscription>
        + PushAlg<Recipient = Recipient, Subscription = Subscription>,
    Subscription: PartialEq,
{
    /// Sends a test notification to one of the recipient's own subscriptions.
    ///
    /// # Errors
    ///
    /// Returns [`NotSubscribed`] when the subscription is not the recipient's.
    fn test_subscription(&mut self, recipient: &Recipient, subscription: &Subscription) -> Result<(), NotSubscribed> {
        if !self.recipient_subscriptions(recipient).contains(subscription) {
            return Err(NotSubscribed);
        }
        self.push_test(recipient, subscription);
        Ok(())
    }

    /// Forgets every subscription of the recipient, such as when they may no longer be notified.
    fn forget_subscriptions(&mut self, recipient: &Recipient) {
        for subscription in self.recipient_subscriptions(recipient) {
            self.subscription_forget(recipient, &subscription);
        }
    }
}

/// Says that a subscription's push service is not one the application may deliver to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rejected;

/// Says that a subscription is not the recipient's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NotSubscribed;
