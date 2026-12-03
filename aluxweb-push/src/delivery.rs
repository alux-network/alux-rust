use crate::SubscriptionsAlg;
use alux_ext::ext;

/// Derives what a delivery means for the subscription it was sent to.
#[ext(name = DeliveredExt)]
pub impl<This, Recipient, Subscription> This
where
    This: SubscriptionsAlg<Recipient = Recipient, Subscription = Subscription>,
{
    /// Forgets the recipient's subscription when its push service says it is gone, and keeps it
    /// otherwise, a failure included, since it may still work later. Tells whether it was
    /// forgotten.
    fn settle_delivery<Reason>(
        &mut self,
        recipient: &Recipient,
        subscription: &Subscription,
        delivery: &Delivery<Reason>,
    ) -> bool {
        let gone = matches!(delivery, Delivery::Gone);
        if gone {
            self.subscription_forget(recipient, subscription);
        }
        gone
    }
}

/// Says what became of a notification sent to one subscription.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Delivery<Reason> {
    /// The push service took it, to deliver when the device can receive it.
    Delivered,
    /// The subscription is gone: it expired or the device revoked it, so it is to be forgotten.
    Gone,
    /// It was not taken, for the reason given; the subscription may still work later.
    Failed(Reason),
}
