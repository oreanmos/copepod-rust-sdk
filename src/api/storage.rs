use reqwest::Method;

use crate::api::path::route;
use crate::api::spaces::validate_id;
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::MeStorageUsage;

impl CopepodClient {
    /// GET `…/auth/{collection}/me/storage` with the app-user bearer: the signed-in user's own
    /// storage usage. `used_bytes` includes originals kept beside optimised images;
    /// `file_count` and `optimised_saved_bytes` exclude files whose original is kept.
    /// Older servers answer 404 (see `CopepodError::is_route_missing`).
    ///
    /// # Errors
    /// `InvalidArgument` for an empty id.
    pub async fn me_storage_usage(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
    ) -> Result<MeStorageUsage> {
        validate_id("org_id", org_id)?;
        validate_id("app_id", app_id)?;
        validate_id("collection", collection)?;
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/storage",
            org_id,
            app_id,
            collection
        );
        let resp = self.auth_request(Method::GET, &path).await?.send().await?;
        Self::handle_response_pub(resp).await
    }
}
