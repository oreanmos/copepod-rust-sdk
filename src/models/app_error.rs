use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Where an app error report originated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ErrorReportSource {
    /// A client-side (browser/SDK) report.
    Client,
    /// A server-side report.
    Server,
}

/// One app error report in a [`ErrorReportBatch`]. Optional fields are
/// omitted from the JSON when `None`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorReport {
    /// Error kind, e.g. `"TypeError"` (1–128 chars on the server).
    pub kind: String,
    /// Error message (≤ 2 KiB on the server).
    pub message: String,
    /// Stack trace (≤ 32 KiB on the server). The server rejects items without one
    /// per-item, so send it when you have it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<String>,
    /// Where the error was observed.
    pub source: ErrorReportSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    /// Extra structured context; must be a JSON object, ≤ 4 KiB serialized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<serde_json::Value>,
    /// When the error occurred (RFC 3339; the server accepts at most 30 days
    /// back and 24 h ahead).
    pub occurred_at: DateTime<Utc>,
    /// Grouping fingerprint; when `None` the server computes one from the kind
    /// and the stack frames.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
}

/// A batch of error reports for one app: 1–50 items per call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorReportBatch {
    pub items: Vec<ErrorReport>,
}

/// One per-item rejection of a [`ErrorReportBatch`] answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorReportReject {
    /// Index of the rejected item in the submitted `items` array.
    pub index: u64,
    /// Why the item was rejected, e.g. `"invalid_item"`.
    pub code: String,
}

/// The `202` answer of `report_errors`: how many items were stored and which
/// were rejected by index while the rest of the batch was stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorReportResponse {
    pub accepted: u64,
    #[serde(default)]
    pub rejected: Vec<ErrorReportReject>,
}
