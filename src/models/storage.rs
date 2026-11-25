//! Upload results and per-user storage usage (media pipeline).

use serde::{Deserialize, Serialize};

/// Options of [`crate::CopepodClient::upload_file_with_options`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UploadOptions {
    /// Ask for a transient file that the server deletes after its TTL.
    pub transient: bool,
}

/// The server's answer to a file upload. Fields past `size_bytes` are absent on older servers
/// and on apps without a media policy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UploadedFile {
    pub key: String,
    pub filename: String,
    /// The stored size.
    pub size_bytes: u64,
    #[serde(default)]
    pub content_type: Option<String>,
    #[serde(default)]
    pub media_kind: Option<String>,
    #[serde(default)]
    pub original_bytes: Option<u64>,
    #[serde(default)]
    pub optimised: Option<bool>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub expires_at: Option<String>,
}

/// Bytes by media kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageByKind {
    pub image: u64,
    pub audio: u64,
    pub other: u64,
}

/// The signed-in user's own storage usage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeStorageUsage {
    pub used_bytes: u64,
    /// `None` when storage is unlimited.
    pub limit_bytes: Option<u64>,
    pub file_count: u64,
    pub by_kind: StorageByKind,
    pub optimised_saved_bytes: u64,
    pub computed_at: String,
}
