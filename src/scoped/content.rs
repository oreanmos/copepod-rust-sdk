use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{
    ContentTypeInfo, ContentTypeInput, ContentTypePutResult, ContentTypeSummary, ItemsResponse,
};

/// Content-management helpers bound to an organization and application.
#[derive(Debug, Clone)]
pub struct ScopedContentClient<'a> {
    client: &'a CopepodClient,
    org_id: String,
    app_id: String,
}

impl<'a> ScopedContentClient<'a> {
    pub(crate) fn new(client: &'a CopepodClient, org_id: &str, app_id: &str) -> Self {
        Self {
            client,
            org_id: org_id.to_string(),
            app_id: app_id.to_string(),
        }
    }

    /// List the app's content types.
    pub async fn list_types(&self) -> Result<ItemsResponse<ContentTypeSummary>> {
        self.client
            .list_content_types(&self.org_id, &self.app_id)
            .await
    }

    /// Read one content type. See [`CopepodClient::get_content_type`].
    pub async fn get_type(&self, type_name: &str) -> Result<ContentTypeInfo> {
        self.client
            .get_content_type(&self.org_id, &self.app_id, type_name)
            .await
    }

    /// Create or change a content type. See [`CopepodClient::put_content_type`].
    pub async fn put_type(
        &self,
        type_name: &str,
        input: &ContentTypeInput,
        dry_run: bool,
    ) -> Result<ContentTypePutResult> {
        self.client
            .put_content_type(&self.org_id, &self.app_id, type_name, input, dry_run)
            .await
    }

    /// Take a type back from code. See [`CopepodClient::manage_content_type_here`].
    pub async fn manage_type_here(&self, type_name: &str) -> Result<ContentTypeInfo> {
        self.client
            .manage_content_type_here(&self.org_id, &self.app_id, type_name)
            .await
    }

    /// Delete an empty type. See [`CopepodClient::delete_content_type`].
    pub async fn delete_type(&self, type_name: &str) -> Result<()> {
        self.client
            .delete_content_type(&self.org_id, &self.app_id, type_name)
            .await
    }
}
