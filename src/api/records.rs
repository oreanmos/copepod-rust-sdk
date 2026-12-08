use serde_json::Value;

use crate::api::path::{route, validate_segment, with_query};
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
    /// Platform administrators and API keys can resolve; a user (JWT) caller gets
    /// `identity_conflict` with `rows: []`. The row, its sessions and its one-time tokens go; the
    /// other account keeps every id-keyed row, but the id's refresh families all end, so the kept
    /// account signs in again too.
    ///
    /// A `keep` that names a collection that does not hold the id, or the collection being
    /// deleted, is answered 409 `identity_conflict` with `rows` (not `identity_resolution_stale`,
    /// which means the id no longer collides).
    ///
    /// `collection`, `record_id` and `keep` are checked like every SDK id (one plain path segment,
    /// else `InvalidArgument` before any request). A refusal arrives as a typed error:
    /// [`crate::error::CopepodError::is_identity_conflict`] (read `api_details()["rows"]`),
    /// [`crate::error::CopepodError::is_invalid_identity_resolution`] or
    /// [`crate::error::CopepodError::is_identity_resolution_stale`].
    pub async fn delete_record_resolving_identity_conflict(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        record_id: &str,
        keep: &str,
    ) -> Result<()> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/records/{collection}/{record_id}",
            org_id,
            app_id,
            collection,
            record_id
        );
        validate_segment("keep", keep)?;
        let keep = format!("keep:{keep}");
        let path = with_query(path, &[("resolve_identity_conflict", keep.as_str())]);
        self.delete(&path).await
    }
}
