use crate::{DeliveredExt as _, Delivery, NotSubscribed, PushAlg, Pushed, SubscribingExt as _, SubscriptionsAlg};
use alux_ext::ext;
use alux_laws::laws;
use anyhow::{Result, ensure};
use std::fmt::Debug;

/// Makes the values a law needs that only an interpreter knows how to make.
pub trait PushSamplesAlg {
    /// Identifies who is notified.
    type Recipient;
    /// Identifies a device's push subscription.
    type Subscription;

    /// Makes the `n`th recipient, one the interpreter holds; different `n` make different ones.
    fn push_sample_recipient(&mut self, n: usize) -> Self::Recipient;

    /// Makes the `n`th subscription, one the application may deliver to; the same `n` makes the
    /// same one.
    fn push_sample_subscription(&self, n: usize) -> Self::Subscription;
}

/// Hands the pushes an interpreter was asked for back to a law.
pub trait PushedAlg {
    /// Identifies who is notified.
    type Recipient;
    /// Holds what a recipient is notified of.
    type Notification;
    /// Identifies a device's push subscription.
    type Subscription;

    /// Returns every push requested since the last call, in request order, and no other
    /// consequence.
    fn pushed_take(&mut self) -> Vec<Pushed<Self::Recipient, Self::Notification, Self::Subscription>>;
}

/// What every interpreter of push notifications must do.
#[ext(name = PushLaws, defunc(via = laws))]
pub impl<This, Recipient, Notification, Subscription> This
where
    This: SubscriptionsAlg<Recipient = Recipient, Subscription = Subscription>
        + PushAlg<Recipient = Recipient, Notification = Notification, Subscription = Subscription>
        + PushSamplesAlg<Recipient = Recipient, Subscription = Subscription>
        + PushedAlg<Recipient = Recipient, Notification = Notification, Subscription = Subscription>,
    Recipient: Clone + PartialEq + Debug,
    Notification: PartialEq + Debug,
    Subscription: Clone + PartialEq + Debug,
{
    /// A recipient holds each subscription once, in registration order, until it is
    /// forgotten; another recipient's subscriptions are their own.
    fn subscriptions_are_kept_once(&mut self) -> Result<()> {
        let recipient = self.push_sample_recipient(1);
        let other = self.push_sample_recipient(2);
        let (first, second) = (self.push_sample_subscription(1), self.push_sample_subscription(2));
        ensure!(self.subscription_register(&recipient, first.clone()).is_ok(), "a subscription was rejected");
        ensure!(self.subscription_register(&recipient, second.clone()).is_ok(), "a subscription was rejected");
        ensure!(self.subscription_register(&recipient, first.clone()).is_ok(), "subscribing again was rejected");
        let held = self.recipient_subscriptions(&recipient);
        ensure!(held == vec![first.clone(), second.clone()], "the recipient holds {held:?}");
        ensure!(self.recipient_subscriptions(&other).is_empty(), "another recipient holds a subscription");
        self.subscription_forget(&recipient, &first);
        ensure!(self.recipient_subscriptions(&recipient) == vec![second], "forgetting kept the subscription");
        self.forget_subscriptions(&recipient);
        ensure!(self.recipient_subscriptions(&recipient).is_empty(), "forgetting all kept a subscription");
        Ok(())
    }

    /// A recipient tests only their own subscription, and testing pushes to it alone.
    fn only_own_subscriptions_are_tested(&mut self) -> Result<()> {
        let recipient = self.push_sample_recipient(1);
        let other = self.push_sample_recipient(2);
        let subscription = self.push_sample_subscription(1);
        ensure!(self.subscription_register(&recipient, subscription.clone()).is_ok(), "a subscription was rejected");
        self.pushed_take();
        ensure!(self.test_subscription(&recipient, &subscription).is_ok(), "testing one's own subscription failed");
        let test = Pushed::Test { recipient: recipient.clone(), subscription: subscription.clone() };
        ensure!(self.pushed_take() == vec![test], "testing a subscription did not push to it");
        let denied = self.test_subscription(&other, &subscription);
        ensure!(denied == Err(NotSubscribed), "someone tested another's subscription");
        ensure!(self.pushed_take().is_empty(), "testing another's subscription pushed");
        Ok(())
    }

    /// A delivery its push service says is gone forgets that subscription alone; one that
    /// was delivered or failed keeps it.
    fn gone_subscriptions_are_forgotten(&mut self) -> Result<()> {
        let recipient = self.push_sample_recipient(1);
        let (first, second) = (self.push_sample_subscription(1), self.push_sample_subscription(2));
        ensure!(self.subscription_register(&recipient, first.clone()).is_ok(), "a subscription was rejected");
        ensure!(self.subscription_register(&recipient, second.clone()).is_ok(), "a subscription was rejected");
        let delivered: Delivery<&str> = Delivery::Delivered;
        ensure!(!self.settle_delivery(&recipient, &first, &delivered), "a delivered subscription was forgotten");
        let failed = Delivery::Failed("the push service was unreachable");
        ensure!(!self.settle_delivery(&recipient, &first, &failed), "a failed subscription was forgotten");
        let held = self.recipient_subscriptions(&recipient);
        ensure!(held == vec![first.clone(), second.clone()], "settling a delivery left {held:?}");
        let gone: Delivery<&str> = Delivery::Gone;
        ensure!(self.settle_delivery(&recipient, &first, &gone), "a gone subscription was kept");
        let held = self.recipient_subscriptions(&recipient);
        ensure!(held == vec![second], "settling a gone delivery left {held:?}");
        Ok(())
    }
}
