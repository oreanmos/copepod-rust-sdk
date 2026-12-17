//! Content entries, drafts and versions (copepod reference.md §5, §7).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::content::ContentProblem;
use super::content_members::ContentReview;

/// Whether an entry is on the website.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentEntryState {
    /// Never published.
    Draft,
    /// Visitors see it.
    Live,
    /// Removed from the website; draft and versions are kept.
    TakenDown,
    /// A state this SDK does not know (added by a newer server).
    #[serde(other)]
    Unknown,
}

/// The live version inside an entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentLive {
    pub version: u32,
    pub published_at: DateTime<Utc>,
    pub data: Value,
}

/// A waiting publish or take-down.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentSchedule {
    /// `publish` or `unpublish`.
    pub action: String,
    pub at: DateTime<Utc>,
    /// Why the last attempt failed.
    #[serde(default)]
    pub error: Option<String>,
}

/// One entry, as every admin entry route answers it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub type_name: String,
    pub state: ContentEntryState,
    /// The live slug.
    #[serde(default)]
    pub slug: Option<String>,
    /// The unpublished values, when something waits to be published.
    #[serde(default)]
    pub draft: Option<Value>,
    pub has_changes: bool,
    /// How many top-level fields the draft changes.
    #[serde(default)]
    pub changes: u32,
    /// The website address it has, or would have once published.
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub live: Option<ContentLive>,
    /// The newest version number; 0 if never published.
    #[serde(default)]
    pub last_version: u32,
    #[serde(default)]
    pub taken_down_at: Option<DateTime<Utc>>,
    /// `submitted` while a writer waits for review, `sent_back` after a publisher returned it.
    #[serde(default)]
    pub review_state: Option<String>,
    /// Who sent the draft in or back, and with what note; `None` outside review.
    #[serde(default)]
    pub review: Option<ContentReview>,
    /// Send this back with the next write.
    pub rev: i64,
    #[serde(default)]
    pub schedule: Option<ContentSchedule>,
    #[serde(default)]
    pub problems: Vec<ContentProblem>,
    #[serde(default)]
    pub warnings: Vec<ContentProblem>,
    pub created: DateTime<Utc>,
    pub created_by: String,
    pub updated: DateTime<Utc>,
    /// A user id, or `key:<api key id>`.
    pub updated_by: String,
    pub updated_by_name: String,
}

/// One row of the entry list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentEntrySummary {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub slug: Option<String>,
    pub state: ContentEntryState,
    pub has_changes: bool,
    #[serde(default)]
    pub changes: u32,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub live_version: Option<u32>,
    #[serde(default)]
    pub schedule: Option<ContentSchedule>,
    #[serde(default)]
    pub taken_down_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub review_state: Option<String>,
    pub updated: DateTime<Utc>,
    pub updated_by_name: String,
}

/// How many entries of the type are in each state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[non_exhaustive]
pub struct ContentCounts {
    #[serde(default)]
    pub all: u64,
    #[serde(default)]
    pub live: u64,
    #[serde(default)]
    pub drafts: u64,
    #[serde(default)]
    pub review: u64,
    #[serde(default)]
    pub scheduled: u64,
    #[serde(default)]
    pub taken_down: u64,
}

/// Answer of `GET …/content/types/{type}/entries`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentEntryList {
    pub items: Vec<ContentEntrySummary>,
    pub page: u32,
    pub per_page: u32,
    pub total_items: u64,
    pub total_pages: u32,
    #[serde(default)]
    pub counts: ContentCounts,
}

/// Query of the entry list. Unset fields are not sent.
#[derive(Debug, Clone, Default)]
pub struct ContentEntriesQuery {
    /// `all`, `live`, `drafts`, `review`, `scheduled` or `taken_down`.
    pub status: Option<String>,
    pub q: Option<String>,
    pub page: Option<u32>,
    /// At most 100.
    pub per_page: Option<u32>,
    /// `-updated` (default), `updated`, `title` or `-title`.
    pub sort: Option<String>,
}

/// Body of `POST …/content/entries/{id}/publish`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContentPublishRequest {
    /// The `rev` of the entry you read.
    pub rev: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Publish later: at least one minute and at most 366 days ahead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<DateTime<Utc>>,
}

/// One row of `GET …/content/entries/{id}/versions`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentVersionSummary {
    pub version: u32,
    #[serde(default)]
    pub note: String,
    pub published_at: DateTime<Utc>,
    pub published_by_name: String,
    /// Whether visitors see this version now.
    pub live: bool,
}

/// Answer of `GET …/content/entries/{id}/versions/{n}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentVersion {
    pub version: u32,
    #[serde(default)]
    pub note: String,
    pub published_at: DateTime<Utc>,
    pub published_by_name: String,
    pub data: Value,
}
