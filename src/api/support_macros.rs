use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{ListResult, SupportMacro};

impl CopepodClient {
    /// List support macros for an organization.
    pub async fn list_macros(&self, org_id: &str) -> Result<ListResult<SupportMacro>> {
        self.get(&route!("api/platform/orgs/{org_id}/support/macros", org_id))
            .await
    }

    /// Create a support macro.
    pub async fn create_macro(
        &self,
        org_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<SupportMacro> {
        self.post(
            &route!("api/platform/orgs/{org_id}/support/macros", org_id),
            body,
        )
        .await
    }

    /// Update a support macro.
    pub async fn update_macro(
        &self,
        org_id: &str,
        macro_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<SupportMacro> {
        self.patch(
            &route!(
                "api/platform/orgs/{org_id}/support/macros/{macro_id}",
                org_id,
                macro_id
            ),
            body,
        )
        .await
    }

    /// Delete a support macro.
    pub async fn delete_macro(&self, org_id: &str, macro_id: &str) -> Result<()> {
        self.delete(&route!(
            "api/platform/orgs/{org_id}/support/macros/{macro_id}",
            org_id,
            macro_id
        ))
        .await
    }
}
