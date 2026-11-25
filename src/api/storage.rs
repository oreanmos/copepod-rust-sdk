use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::MeStorageUsage;

impl CopepodClient {
    /// GET `…/auth/{collection}/me/storage` with the app-user bearer.
    pub async fn me_storage_usage(
        &self,
        _org_id: &str,
        _app_id: &str,
        _collection: &str,
    ) -> Result<MeStorageUsage> {
        unimplemented!("launch-r7 S7")
    }
}
