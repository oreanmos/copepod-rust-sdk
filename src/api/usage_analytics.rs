use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::Result;

impl CopepodClient {
    /// Get usage analytics for an organization.
    pub async fn get_usage_analytics(&self, org_id: &str) -> Result<serde_json::Value> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/usage/analytics",
            org_id
        ))
        .await
    }
}
