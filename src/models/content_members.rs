//! Writers, publishers, invitations and review (copepod T70, reference.md §5 and §11).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// What a person may do with an app's content. Neither role may manage types or settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentMemberRole {
    /// Writes drafts and sends them in for review.
    Writer,
    /// Also publishes, takes down, restores and sends drafts back.
    Publisher,
    /// A role this SDK does not know (added by a newer server). Never sent.
    #[serde(other)]
    Unknown,
}

/// A person who writes for one app's content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentMember {
    pub user_id: String,
    pub email: String,
    pub name: String,
    pub role: ContentMemberRole,
    /// When the person was added.
    pub since: DateTime<Utc>,
}

/// An invitation that has not been accepted yet. The token only travels by email.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentInvite {
    pub id: String,
    pub email: String,
    pub role: ContentMemberRole,
    /// After this time the invitation no longer works.
    pub expires: DateTime<Utc>,
}

/// The answer of `list_content_members`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentMemberList {
    pub items: Vec<ContentMember>,
    /// Invitations still waiting.
    pub invites: Vec<ContentInvite>,
}

/// What an accepted invitation made the person.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentInviteAccepted {
    pub org_id: String,
    pub app_id: String,
    pub role: ContentMemberRole,
}

/// An app whose content the signed-in person writes for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentApp {
    pub org_id: String,
    pub org_name: String,
    pub app_id: String,
    pub app_name: String,
    pub role: ContentMemberRole,
}

/// Where an entry stands in review.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentReview {
    /// `submitted` while a writer waits for a publisher, `sent_back` after a publisher returned
    /// the draft.
    pub state: String,
    /// The note of the last submit or send back.
    #[serde(default)]
    pub note: Option<String>,
    /// Who wrote that note.
    #[serde(default)]
    pub by_name: Option<String>,
    #[serde(default)]
    pub at: Option<DateTime<Utc>>,
}
