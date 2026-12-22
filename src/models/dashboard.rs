use serde::{Deserialize, Serialize};

/// High-level dashboard statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardStats {
    #[serde(default)]
    pub total_users: Option<u64>,
    #[serde(default)]
    pub total_apps: Option<u64>,
    #[serde(default)]
    pub total_orgs: Option<u64>,
    #[serde(default)]
    pub total_records: Option<u64>,
    #[serde(default)]
    pub storage_used: Option<u64>,
}

/// A single metrics data point. No route answers with it; see [`ServerMetricsPoint`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricsPoint {
    pub timestamp: String,
    pub value: f64,
    #[serde(default)]
    pub label: Option<String>,
}

/// Graph data for dashboard charts. No route answers with it; see [`DashboardGraphs`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphData {
    pub label: String,
    pub points: Vec<MetricsPoint>,
}

/// Requests in one hour.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourlyRequestCount {
    /// The start of the hour, ISO 8601.
    pub hour: String,
    pub count: u64,
}

/// Requests answered with one class of status.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusCount {
    /// `2xx`, `4xx`, ...
    pub status_group: String,
    pub count: u64,
}

/// Requests answered by one handler.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandlerCount {
    pub handler_group: String,
    pub handler_action: String,
    pub count: u64,
}

/// Request counts over the last `hours`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardGraphs {
    pub hours: u32,
    pub hourly_distribution: Vec<HourlyRequestCount>,
    pub status_distribution: Vec<StatusCount>,
    pub top_handlers: Vec<HandlerCount>,
}

/// One CPU and memory sample.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerMetricsPoint {
    /// ISO 8601.
    pub timestamp: String,
    /// 0 to 100.
    pub cpu_percent: f64,
    pub memory_used_bytes: u64,
    pub memory_total_bytes: u64,
}

/// CPU and memory over the last `hours`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerMetrics {
    pub hours: u32,
    pub points: Vec<ServerMetricsPoint>,
}

/// Server resource information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceInfo {
    #[serde(default)]
    pub cpu_usage: Option<f64>,
    #[serde(default)]
    pub memory_usage: Option<f64>,
    #[serde(default)]
    pub disk_usage: Option<DiskUsage>,
}

/// Disk usage details.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskUsage {
    pub total: u64,
    pub used: u64,
    pub available: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationsBackupSummary {
    pub total: u64,
    pub protected: u64,
    pub degraded: u64,
    pub critical: u64,
    pub disabled: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationsDeploymentSummary {
    pub total: u64,
    pub running: u64,
    pub pending: u64,
    pub failed: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationsClusterSummary {
    pub groups: u64,
    pub active_groups: u64,
    pub active_moves: u64,
    pub ambiguous_moves: u64,
    pub critical_moves: u64,
    pub stale_after_minutes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationsRecoverySummary {
    pub break_glass_configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationsAction {
    pub severity: String,
    pub title: String,
    pub detail: String,
    pub href: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationsSummary {
    pub status: String,
    pub generated_at: String,
    pub backup: OperationsBackupSummary,
    pub deployments: OperationsDeploymentSummary,
    pub cluster: OperationsClusterSummary,
    pub recovery: OperationsRecoverySummary,
    pub actions: Vec<OperationsAction>,
}
