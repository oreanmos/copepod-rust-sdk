use crate::api::path::{route, seg_path};
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{SignedUrlRequest, SignedUrlResponse};

impl CopepodClient {
    /// Create a signed URL for a file.
    pub async fn create_signed_url(
        &self,
        app_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<SignedUrlResponse> {
        self.post(
            &route!("api/platform/apps/{app_id}/files/sign", app_id),
            body,
        )
        .await
    }

    /// Create a signed URL for a file using the typed request model.
    pub async fn create_file_signed_url(
        &self,
        app_id: &str,
        body: &SignedUrlRequest,
    ) -> Result<SignedUrlResponse> {
        self.create_signed_url(app_id, body).await
    }

    /// Download a file using a signed key.
    pub async fn get_signed_file(&self, app_id: &str, key: &str) -> Result<bytes::Bytes> {
        let resp = self
            .auth_request(
                reqwest::Method::GET,
                &route!("api/platform/apps/{app_id}/files/signed/{key}", app_id; key = seg_path("key", key)?),
            )
            .await?
            .send()
            .await?;
        let status = resp.status();
        if status.is_success() {
            Ok(resp.bytes().await?)
        } else {
            let bytes = resp.bytes().await.unwrap_or_default();
            let (code, message) = crate::client::decode_error_body(&bytes);
            Err(crate::error::CopepodError::Api {
                status: status.as_u16(),
                code,
                message,
            })
        }
    }
}
