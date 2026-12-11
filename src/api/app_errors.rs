use reqwest::Method;

use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};
use crate::models::{ErrorReportBatch, ErrorReportResponse};

/// A batch carries at most 50 reports (the server's limit).
const MAX_BATCH_ITEMS: usize = 50;

impl CopepodClient {
    /// Report app error batches for an application
    /// (`POST .../apps/{app_id}/errors/reports`).
    ///
    /// API-key-only: the configured app API key is sent in `X-API-Key` (never a
    /// Bearer token) and must carry the
    /// [`API_KEY_SCOPE_ERRORS_WRITE`](crate::models::API_KEY_SCOPE_ERRORS_WRITE) scope.
    /// Without a configured API key the call fails with
    /// [`CopepodError::Auth`] before any request. The server answers `202`
    /// with `accepted` and the per-item `rejected` list (bad items are
    /// rejected alone by index while the rest of the batch is stored); a batch
    /// must carry 1–50 items, anything else is refused with
    /// [`CopepodError::InvalidArgument`] before any request. Over 600 accepted
    /// reports a minute per app per node the server answers `429 rate_limited`.
    pub async fn report_errors(
        &self,
        org_id: &str,
        app_id: &str,
        body: &ErrorReportBatch,
    ) -> Result<ErrorReportResponse> {
        if body.items.is_empty() || body.items.len() > MAX_BATCH_ITEMS {
            return Err(CopepodError::InvalidArgument(format!(
                "an error report batch carries between 1 and {MAX_BATCH_ITEMS} items, got {}",
                body.items.len()
            )));
        }
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/errors/reports",
            org_id,
            app_id
        );
        let request = self.api_key_request(Method::POST, &path)?.json(body);
        let response = request.send().await?;
        Self::handle_response_pub(response).await
    }
}
