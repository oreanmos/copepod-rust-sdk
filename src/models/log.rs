use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// An action log entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionLog {
    pub id: String,
    /// What the handler did (`list`, `create`, ...); `handler_action` on the wire.
    #[serde(alias = "handler_action")]
    pub action: String,
    /// What it did it to (`collections`, `roles`, ...).
    #[serde(default)]
    pub handler_group: Option<String>,
    #[serde(default)]
    pub http_method: Option<String>,
    #[serde(default)]
    pub request_path: Option<String>,
    #[serde(default)]
    pub status_code: Option<u16>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub org_id: Option<String>,
    #[serde(default)]
    pub user_email: Option<String>,
    #[serde(default)]
    pub user_id: Option<String>,
    #[serde(default)]
    pub app_id: Option<String>,
    #[serde(default)]
    pub collection: Option<String>,
    #[serde(default)]
    pub record_id: Option<String>,
    /// `ip_address` on the wire.
    #[serde(default, alias = "ip_address")]
    pub ip: Option<String>,
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
    pub created: DateTime<Utc>,
}

/// Aggregated log statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogStats {
    pub total: u64,
    #[serde(default)]
    pub by_action: Option<serde_json::Value>,
    #[serde(default)]
    pub by_user: Option<serde_json::Value>,
}

/// Filter parameters for log queries.
#[derive(Debug, Clone, Default, Serialize)]
pub struct LogFilter {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_page: Option<u32>,
}
