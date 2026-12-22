use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::Result;
use crate::list_answer::ListAnswer;
use crate::models::{Collection, ListResult};

impl CopepodClient {
    /// List all collections in an app.
    ///
    /// The server answers with every collection as a bare array; it is
    /// returned as one full page.
    pub async fn list_collections(
        &self,
        org_id: &str,
        app_id: &str,
    ) -> Result<ListResult<Collection>> {
        let answer: ListAnswer<Collection> = self
            .get(&route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/collections",
                org_id,
                app_id
            ))
            .await?;
        Ok(answer.0)
    }

    /// Get a collection by ID or name.
    pub async fn get_collection(
        &self,
        org_id: &str,
        app_id: &str,
        collection_id: &str,
    ) -> Result<Collection> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/collections/{collection_id}",
            org_id,
            app_id,
            collection_id
        ))
        .await
    }

    /// Create a new collection.
    pub async fn create_collection(
        &self,
        org_id: &str,
        app_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<Collection> {
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/collections",
                org_id,
                app_id
            ),
            body,
        )
        .await
    }

    /// Update a collection.
    pub async fn update_collection(
        &self,
        org_id: &str,
        app_id: &str,
        collection_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<Collection> {
        self.patch(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/collections/{collection_id}",
                org_id,
                app_id,
                collection_id
            ),
            body,
        )
        .await
    }

    /// Delete a collection.
    pub async fn delete_collection(
        &self,
        org_id: &str,
        app_id: &str,
        collection_id: &str,
    ) -> Result<()> {
        self.delete(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/collections/{collection_id}",
            org_id,
            app_id,
            collection_id
        ))
        .await
    }
}
