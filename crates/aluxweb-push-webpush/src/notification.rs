use serde::{Deserialize, Serialize};

/// Carries what a service worker shows for one push.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NotificationPayload {
    /// The notification's title.
    pub title: String,
    /// The notification's text.
    pub body: String,
    /// An image shown in the notification.
    pub image: Option<String>,
    /// Names the app icon shown beside the notification, instead of the image or site favicon.
    pub icon: Option<String>,
    /// The page opened when the notification is clicked.
    pub url: String,
    /// Groups notifications about one subject into a single one listing their messages, newest
    /// first; empty shows the notification on its own.
    pub tag: String,
    /// Identifies the edition, withdrawn alone or with the merged notification that holds it.
    pub edition: String,
    /// The buttons shown on the notification.
    pub actions: Vec<NotificationAction>,
    /// Tells the service worker to take the edition back instead of showing it.
    pub withdrawn: bool,
    /// Shows the notification without sound or vibration.
    #[serde(default)]
    pub silent: bool,
}

/// Offers one button on a shown notification.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NotificationAction {
    /// Identifies the button to the service worker.
    pub action: String,
    /// The button's label.
    pub title: String,
    /// An icon shown on the button.
    pub icon: Option<String>,
}
