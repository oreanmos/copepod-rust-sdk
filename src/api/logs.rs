use reqwest::Method;
use serde_json::Value;

use crate::api::path::{route, with_query};
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{ActionLog, ListResult, LogStats};

impl CopepodClient {
    /// List action logs (with optional query parameters).
    pub async fn list_logs(&self) -> Result<ListResult<ActionLog>> {
        self.get("api/platform/logs").await
    }

    /// Get a single log entry by ID.
    pub async fn get_log(&self, id: &str) -> Result<ActionLog> {
        self.get(&route!("api/platform/logs/{id}", id)).await
    }

    /// Get aggregated log statistics. The series cover the last 24 hours.
    pub async fn get_log_stats(&self) -> Result<LogStats> {
        self.get("api/platform/logs/stats").await
    }

    /// Delete logs older than the given number of days. Answers
    /// `{deleted, retention_days}`.
    pub async fn cleanup_logs(&self, days: u32) -> Result<Value> {
        let path = with_query(
            "api/platform/logs/cleanup".to_string(),
            &[("days", &days.to_string())],
        );
        let resp = self
            .auth_request(Method::DELETE, &path)
            .await?
            .send()
            .await?;
        Self::handle_response_pub(resp).await
    }
}
