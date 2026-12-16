//! Content types, website settings and previews (copepod reference.md §3, §7, §11).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Whether a type has many entries or exactly one (part of the type routes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentTypeKind {
    /// Many entries, such as blog posts.
    Collection,
    /// A single page with exactly one entry.
    Single,
    /// A kind this SDK does not know (added by a newer server).
    #[serde(other)]
    Unknown,
}

/// Where a type is defined (part of the type routes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentManagedBy {
    /// Edited in the dashboard.
    Admin,
    /// Defined in the website's code and pushed; read-only in the dashboard.
    Code,
    /// A value this SDK does not know (added by a newer server).
    #[serde(other)]
    Unknown,
}

/// One row of `GET …/content/types`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentTypeSummary {
    pub name: String,
    pub label: String,
    pub kind: ContentTypeKind,
    pub public: bool,
    pub managed_by: ContentManagedBy,
    pub entry_count: u64,
}

/// A stored type: `GET …/content/types/{type}`, `…/manage-here`, and the `type` of a `PUT`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentTypeInfo {
    pub name: String,
    pub label: String,
    /// What one entry is called, e.g. "Blog post".
    #[serde(default)]
    pub singular: Option<String>,
    pub kind: ContentTypeKind,
    #[serde(default)]
    pub path: Option<String>,
    pub public: bool,
    #[serde(default)]
    pub review: bool,
    #[serde(default)]
    pub title_field: Option<String>,
    pub managed_by: ContentManagedBy,
    /// Field definitions as reference §4 describes them.
    pub fields: Vec<Value>,
    /// Absent in the answer to a dry run.
    #[serde(default)]
    pub collection_id: Option<String>,
    /// Absent (zero) in the answer to a `PUT`.
    #[serde(default)]
    pub entry_count: u64,
    /// Absent in the answer to a `PUT`.
    #[serde(default)]
    pub updated: Option<DateTime<Utc>>,
}

/// Body of `PUT …/content/types/{type}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContentTypeInput {
    pub label: String,
    /// What one entry is called, e.g. "Blog post".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub singular: Option<String>,
    pub kind: ContentTypeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub public: bool,
    pub review: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_field: Option<String>,
    pub managed_by: ContentManagedBy,
    pub fields: Vec<Value>,
    /// Accept changes that empty stored values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_destructive: Option<bool>,
    /// Turn an existing ordinary collection into a content type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adopt: Option<bool>,
}

/// One change a `PUT …/content/types/{type}` makes (or would make).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentTypeChange {
    /// `create_type`, `add_field`, `remove_field`, `change_field_kind`, …
    pub kind: String,
    #[serde(default)]
    pub field: Option<String>,
    pub detail: String,
}

/// Answer of `PUT …/content/types/{type}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentTypePutResult {
    #[serde(rename = "type")]
    pub content_type: ContentTypeInfo,
    pub changes: Vec<ContentTypeChange>,
    pub destructive: bool,
    pub applied: bool,
}

/// One problem or warning of an entry or a type definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentProblem {
    /// A path such as `body` or `sections.0.heading`.
    pub field: String,
    pub code: String,
    /// A full sentence that can be shown as is.
    pub message: String,
}

/// `details` of a 409 `content_revision_conflict`: who saved first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentRevisionConflict {
    pub rev: i64,
    pub updated: DateTime<Utc>,
    pub updated_by_name: String,
}

/// Website settings: `GET` and `PUT …/content/settings`.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentSettings {
    pub site_url: String,
    pub preview_path: String,
    pub webhook_path: String,
    pub keep_versions: u16,
    /// Only in the answer of the `PUT` that first creates the webhook.
    #[serde(default)]
    pub webhook_secret: Option<String>,
    /// The outbound webhook that refreshes the website, when there is one.
    #[serde(default)]
    pub webhook_id: Option<String>,
}

impl std::fmt::Debug for ContentSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContentSettings")
            .field("site_url", &self.site_url)
            .field("preview_path", &self.preview_path)
            .field("webhook_path", &self.webhook_path)
            .field("keep_versions", &self.keep_versions)
            .field(
                "webhook_secret",
                &self.webhook_secret.as_ref().map(|_| "<redacted>"),
            )
            .field("webhook_id", &self.webhook_id)
            .finish()
    }
}

/// Body of `PUT …/content/settings`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContentSettingsUpdate {
    pub site_url: String,
    pub preview_path: String,
    pub webhook_path: String,
    pub keep_versions: u16,
}

/// Answer of `POST …/content/settings/test-webhook`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentWebhookTest {
    pub delivered: bool,
    /// The website's HTTP status; `None` when it did not answer.
    #[serde(default)]
    pub status: Option<u16>,
    pub message: String,
}

/// Answer of `POST …/content/preview-tokens`.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentPreviewToken {
    pub token: String,
    /// The website's preview page, with the token in its query string.
    pub url: String,
    pub expires: DateTime<Utc>,
}

impl std::fmt::Debug for ContentPreviewToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContentPreviewToken")
            .field("token", &"<redacted>")
            .field("url", &"<redacted>")
            .field("expires", &self.expires)
            .finish()
    }
}
