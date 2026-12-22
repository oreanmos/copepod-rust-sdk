use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::dashboard::{HandlerCount, HourlyRequestCount, StatusCount};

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

/// Aggregated log statistics: the totals, and what happened over the last `hours`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogStats {
    pub hours: u32,
    pub stats: LogTotals,
    pub hourly_distribution: Vec<HourlyRequestCount>,
    pub status_distribution: Vec<StatusCount>,
    pub top_handlers: Vec<HandlerCount>,
}

/// Request totals over every log entry that is still kept.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogTotals {
    pub total_requests: u64,
    pub success_count: u64,
    pub error_count: u64,
    pub exception_count: u64,
    pub avg_duration_ms: f64,
    pub requests_last_24h: u64,
    pub errors_last_24h: u64,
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
