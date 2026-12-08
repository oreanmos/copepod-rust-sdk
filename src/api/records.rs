use serde_json::Value;

use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::Result;
use crate::query::RecordQueryBuilder;

impl CopepodClient {
    /// Start building a record query for a collection.
    pub fn records<'a>(
        &'a self,
        org_id: &str,
        app_id: &str,
        collection: &str,
    ) -> RecordQueryBuilder<'a> {
        match (|| -> Result<String> {
            Ok(route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/records/{collection}",
                org_id,
                app_id,
                collection
            ))
        })() {
            Ok(path) => RecordQueryBuilder::new(self, path),
            Err(error) => RecordQueryBuilder::invalid(self, error),
        }
    }

    /// Create a new record in a collection.
    pub async fn create_record(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        body: &impl serde::Serialize,
    ) -> Result<Value> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/records/{collection}",
            org_id,
            app_id,
            collection
        );
        self.post(&path, body).await
    }

    /// Update an existing record.
    pub async fn update_record(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        record_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<Value> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/records/{collection}/{record_id}",
            org_id,
            app_id,
            collection,
            record_id
        );
        self.patch(&path, body).await
    }

    /// Delete a record.
    pub async fn delete_record(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        record_id: &str,
    ) -> Result<()> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/records/{collection}/{record_id}",
            org_id,
            app_id,
            collection,
            record_id
        );
        self.delete(&path).await
    }

    /// Delete an auth record whose id also exists in another auth collection of the app,
    /// naming the collection that keeps the id (`?resolve_identity_conflict=keep:<keep>`).
    /// Platform administrators only. The row, its sessions and its one-time tokens go; the other
    /// account keeps every id-keyed row.
    pub async fn delete_record_resolving_identity_conflict(
        &self,
        _org_id: &str,
        _app_id: &str,
        _collection: &str,
        _record_id: &str,
        _keep: &str,
    ) -> Result<()> {
        Err(crate::error::CopepodError::InvalidArgument(
            "delete_record_resolving_identity_conflict is not implemented".to_string(),
        ))
    }
}
