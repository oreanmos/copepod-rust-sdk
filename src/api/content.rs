//! Content types and entries (copepod `docs/api-integration-reference.md`, "Content").
//! Admin routes: an organisation admin's session or an API key with `content:*` scopes.

use reqwest::Method;

use super::spaces::base;
use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{ContentTypeSummary, ItemsResponse};

pub(crate) fn content_base(org_id: &str, app_id: &str) -> Result<String> {
    Ok(route!("{base}/content"; base = base(org_id, app_id)?))
}

impl CopepodClient {
    /// List the app's content types (`GET …/content/types`, scope `content:write`).
    ///
    /// Errors: 401 without credentials, 403 without the scope.
    pub async fn list_content_types(
        &self,
        org_id: &str,
        app_id: &str,
    ) -> Result<ItemsResponse<ContentTypeSummary>> {
        let path = format!("{}/types", content_base(org_id, app_id)?);
        self.content_json(Method::GET, &path, None::<&()>).await
    }
}
