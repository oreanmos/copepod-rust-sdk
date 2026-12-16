//! The content media library (copepod reference.md §7 "Media").

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// One file of the library, as the media routes answer it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentMedia {
    pub id: String,
    /// Raised by every file replacement.
    pub rev: u32,
    pub filename: String,
    pub mime: String,
    pub size: u64,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub alt: String,
    #[serde(default)]
    pub caption: String,
    /// Whether a live entry uses it.
    pub public: bool,
    /// The delivery path, also while the file is private.
    pub url: String,
    pub created: DateTime<Utc>,
    pub updated: DateTime<Utc>,
}

/// One place a file is used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentMediaUse {
    pub entry_id: String,
    #[serde(rename = "type")]
    pub type_name: String,
    pub title: String,
    pub field: String,
    /// The live version uses it (otherwise the draft does).
    pub live: bool,
}

/// Answer of `GET …/content/media/{id}`: the file and where it is used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentMediaDetail {
    #[serde(flatten)]
    pub media: ContentMedia,
    #[serde(default)]
    pub used_in: Vec<ContentMediaUse>,
}

/// Answer of `GET …/content/media`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ContentMediaList {
    pub items: Vec<ContentMedia>,
    pub page: u32,
    pub per_page: u32,
    pub total_items: u64,
    pub total_pages: u32,
    /// Files per filter: `all`, `pictures`, `documents`, `unused`, `no_alt`.
    #[serde(default)]
    pub counts: BTreeMap<String, u64>,
}

/// Query of the media list. Unset fields are not sent.
#[derive(Debug, Clone, Default)]
pub struct ContentMediaQuery {
    pub q: Option<String>,
    /// `all`, `pictures`, `documents`, `unused` or `no_alt`.
    pub filter: Option<String>,
    pub page: Option<u32>,
    /// At most 100.
    pub per_page: Option<u32>,
}

/// Body of `PATCH …/content/media/{id}`. Unset fields are left as they are.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ContentMediaUpdate {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
}
