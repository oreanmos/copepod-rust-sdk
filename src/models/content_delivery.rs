//! What a website reads: content delivery (copepod reference.md §9).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One live entry as delivery returns it (reference §9). `data` holds the type's fields;
/// images and files are expanded objects with a `url` path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentDeliveryEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub type_name: String,
    #[serde(default)]
    pub slug: Option<String>,
    /// Where it lives on the website; `None` when the type has no path.
    #[serde(default)]
    pub path: Option<String>,
    pub version: u32,
    /// The first time it went live.
    pub published_at: DateTime<Utc>,
    /// The last publish.
    pub updated_at: DateTime<Utc>,
    pub data: Value,
    /// True when the answer shows a draft because a preview token was sent.
    #[serde(default)]
    pub preview: bool,
}

/// Query of `GET …/content/delivery/{type}`. Unset fields and empty lists are not sent.
#[derive(Debug, Clone, Default)]
pub struct ContentDeliveryQuery {
    /// Copepod's filter language over the type's fields, `id`, `slug`, `published_at` and
    /// `updated_at`.
    pub filter: Option<String>,
    /// Comma-separated names, `-` for descending. Default `-published_at`.
    pub sort: Option<String>,
    /// Search text, 3 to 100 characters.
    pub q: Option<String>,
    /// Field names to return inside `data`.
    pub fields: Vec<String>,
    /// Relation fields to expand, one level deep.
    pub expand: Vec<String>,
    pub page: Option<u32>,
    /// At most 100, default 20.
    pub per_page: Option<u32>,
}

/// Options of a single-entry delivery read.
#[derive(Clone, Default)]
pub struct ContentDeliveryOptions {
    /// Relation fields to expand, one level deep.
    pub expand: Vec<String>,
    /// Field names to return inside `data`.
    pub fields: Vec<String>,
    /// Show the draft of the entry this token was made for. Secret.
    pub preview_token: Option<String>,
}

impl std::fmt::Debug for ContentDeliveryOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContentDeliveryOptions")
            .field("expand", &self.expand)
            .field("fields", &self.fields)
            .field(
                "preview_token",
                &self.preview_token.as_ref().map(|_| "<redacted>"),
            )
            .finish()
    }
}

/// One live address of `GET …/content/delivery/sitemap`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentSitemapItem {
    #[serde(rename = "type")]
    pub type_name: String,
    pub path: String,
    pub updated: DateTime<Utc>,
}
