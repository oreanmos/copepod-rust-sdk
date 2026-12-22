use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{
    DashboardGraphs, DashboardStats, OperationsSummary, ResourceInfo, ServerMetrics,
};

impl CopepodClient {
    /// Get high-level dashboard statistics.
    pub async fn get_dashboard_stats(&self) -> Result<DashboardStats> {
        self.get("api/platform/dashboard/stats").await
    }

    /// Get dashboard graph data for the given number of hours.
    pub async fn get_dashboard_graphs(&self, hours: u32) -> Result<DashboardGraphs> {
        self.get(&format!("api/platform/dashboard/graphs?hours={}", hours))
            .await
    }

    /// Get server metrics for the given number of hours.
    pub async fn get_server_metrics(&self, hours: u32) -> Result<ServerMetrics> {
        self.get(&format!(
            "api/platform/dashboard/server-metrics?hours={}",
            hours
        ))
        .await
    }

    /// Get server resource usage information.
    pub async fn get_resources(&self) -> Result<ResourceInfo> {
        self.get("api/platform/dashboard/resources").await
    }

    /// Get the durable production-operations cockpit summary.
    pub async fn get_operations_summary(&self) -> Result<OperationsSummary> {
        self.get("api/platform/dashboard/operations").await
    }
}
