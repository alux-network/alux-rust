/// Notifies recipients on their subscriptions.
pub trait PushAlg {
    /// Identifies who is notified.
    type Recipient;
    /// Holds what a recipient is notified of.
    type Notification;
    /// Identifies a device's push subscription.
    type Subscription;

    /// Notifies the recipient on every subscription they hold as the push is sent; a recipient
    /// with none receives nothing.
    fn push_send(&mut self, recipient: &Self::Recipient, notification: &Self::Notification);

    /// Takes the notification back from every subscription the recipient holds, as it is no longer
    /// news to them; a device showing none of it shows nothing for it.
    fn push_withdraw(&mut self, recipient: &Self::Recipient, notification: &Self::Notification);

    /// Sends a test notification to one of the recipient's subscriptions.
    fn push_test(&mut self, recipient: &Self::Recipient, subscription: &Self::Subscription);
}

/// Records one push a transition requested, as data.
///
/// Each variant stands for one call to [`PushAlg`](crate::PushAlg), so an interpreter that
/// journals or tests consequences keeps them in one list.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Pushed<Recipient, Notification, Subscription> {
    /// Stands for [`PushAlg::push_send`](crate::PushAlg::push_send).
    Sent {
        /// The recipient notified.
        recipient: Recipient,
        /// What they are notified of.
        notification: Notification,
    },
    /// Stands for [`PushAlg::push_withdraw`](crate::PushAlg::push_withdraw).
    Withdrawn {
        /// The recipient whose notification is taken back.
        recipient: Recipient,
        /// What they were notified of.
        notification: Notification,
    },
    /// Stands for [`PushAlg::push_test`](crate::PushAlg::push_test).
    Test {
        /// The recipient notified.
        recipient: Recipient,
        /// The subscription notified.
        subscription: Subscription,
    },
}
