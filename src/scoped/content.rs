use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{ContentTypeSummary, ItemsResponse};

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
}
