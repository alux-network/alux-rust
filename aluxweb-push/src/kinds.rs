/// Remembers which kinds of notification each recipient hears; a kind is heard until turned off.
pub trait PushKindsAlg {
    /// Identifies whose choice it is.
    type Recipient;
    /// Names one kind of notification, such as bans or reservation news.
    type Kind;

    /// Lists every kind of notification this application sends, in the order people see them.
    fn push_kinds(&self) -> Vec<Self::Kind>;
    /// Tells whether the recipient hears the kind.
    fn push_kind_heard(&self, recipient: &Self::Recipient, kind: &Self::Kind) -> bool;
    /// Keeps whether the recipient hears the kind.
    fn push_kind_keep(&mut self, recipient: &Self::Recipient, kind: &Self::Kind, heard: bool);
}
