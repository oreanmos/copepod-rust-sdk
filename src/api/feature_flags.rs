use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{FeatureFlag, ItemsResponse};

impl CopepodClient {
    /// List feature flags for an app.
    pub async fn list_flags(&self, app_id: &str) -> Result<ItemsResponse<FeatureFlag>> {
        self.get(&route!("api/platform/apps/{app_id}/flags", app_id))
            .await
    }

    /// Create a feature flag.
    pub async fn create_flag(
        &self,
        app_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<FeatureFlag> {
        self.post(&route!("api/platform/apps/{app_id}/flags", app_id), body)
            .await
    }

    /// Update a feature flag.
    pub async fn update_flag(
        &self,
        app_id: &str,
        flag_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<FeatureFlag> {
        self.patch(
            &route!(
                "api/platform/apps/{app_id}/flags/{flag_id}",
                app_id,
                flag_id
            ),
            body,
        )
        .await
    }

    /// Delete a feature flag.
    pub async fn delete_flag(&self, app_id: &str, flag_id: &str) -> Result<()> {
        self.delete(&route!(
            "api/platform/apps/{app_id}/flags/{flag_id}",
            app_id,
            flag_id
        ))
        .await
    }
}
