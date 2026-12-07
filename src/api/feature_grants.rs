use crate::api::path::{route, validate_segment, with_query};
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{FeatureGrant, FeatureGrantInput, ItemsResponse};

impl CopepodClient {
    /// Set a manual feature grant.
    pub async fn set_feature_grant(
        &self,
        org_id: &str,
        app_id: &str,
        body: &FeatureGrantInput,
    ) -> Result<FeatureGrant> {
        self.put(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/grants",
                org_id,
                app_id
            ),
            body,
        )
        .await
    }

    /// List feature grants for a subject.
    pub async fn list_feature_grants(
        &self,
        org_id: &str,
        app_id: &str,
        subject_type: &str,
        subject_id: &str,
    ) -> Result<ItemsResponse<FeatureGrant>> {
        validate_segment("subject_type", subject_type)?;
        validate_segment("subject_id", subject_id)?;
        self.get(&with_query(
            route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/grants",
                org_id,
                app_id
            ),
            &[("subject_type", subject_type), ("subject_id", subject_id)],
        ))
        .await
    }

    /// Delete a feature grant.
    pub async fn delete_feature_grant(
        &self,
        org_id: &str,
        app_id: &str,
        grant_id: &str,
    ) -> Result<()> {
        self.delete(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/grants/{grant_id}",
            org_id,
            app_id,
            grant_id
        ))
        .await
    }
}
