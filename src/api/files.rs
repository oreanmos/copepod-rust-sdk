use bytes::Bytes;
use reqwest::header::AUTHORIZATION;
use reqwest::Method;
use serde_json::Value;

use crate::api::path::route;
use crate::api::spaces::validate_id;
use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};
use crate::models::{ImageTransformRequest, UploadOptions, UploadedFile};

/// Upload path with validated ids and the filename as one percent-encoded segment.
fn upload_path(
    org_id: &str,
    app_id: &str,
    collection: &str,
    record_id: &str,
    filename: &str,
) -> Result<String> {
    validate_id("org_id", org_id)?;
    validate_id("app_id", app_id)?;
    validate_id("collection", collection)?;
    validate_id("record_id", record_id)?;
    if filename.is_empty() || filename == "." || filename == ".." {
        return Err(CopepodError::InvalidArgument(
            "filename must not be empty, '.' or '..'".into(),
        ));
    }
    let mut seg = String::with_capacity(filename.len());
    for b in filename.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            seg.push(b as char);
        } else {
            seg.push_str(&format!("%{b:02X}"));
        }
    }
    Ok(route!(
        "api/platform/orgs/{org_id}/apps/{app_id}/files/{collection}/{record_id}/{seg}",
        org_id,
        app_id,
        collection,
        record_id
    ))
}

impl CopepodClient {
    /// Upload a file to a record field.
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_file(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        record_id: &str,
        data: Vec<u8>,
        filename: &str,
        content_type: &str,
    ) -> Result<Value> {
        let path = upload_path(org_id, app_id, collection, record_id, filename)?;

        let mut builder = self
            .request(Method::POST, &path)
            .header(reqwest::header::CONTENT_TYPE, content_type)
            .body(data);
        if let Some(pair) = self.token_store.get().await {
            builder = builder.header(AUTHORIZATION, format!("Bearer {}", pair.token));
        }

        let resp = builder.send().await?;
        CopepodClient::handle_response_pub(resp).await
    }

    /// Upload a file with options and parse the typed result.
    ///
    /// Same request as [`Self::upload_file`]; `options.transient` adds `?retention=transient`
    /// (older servers ignore it and the file is kept). Media policy refusals arrive as `Api`
    /// errors: see [`CopepodError::media_rejection_code`].
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_file_with_options(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        record_id: &str,
        data: Vec<u8>,
        filename: &str,
        content_type: &str,
        options: &UploadOptions,
    ) -> Result<UploadedFile> {
        let path = upload_path(org_id, app_id, collection, record_id, filename)?;

        let mut builder = self
            .request(Method::POST, &path)
            .header(reqwest::header::CONTENT_TYPE, content_type)
            .body(data);
        if options.transient {
            builder = builder.query(&[("retention", "transient")]);
        }
        if let Some(pair) = self.token_store.get().await {
            builder = builder.header(AUTHORIZATION, format!("Bearer {}", pair.token));
        }

        let resp = builder.send().await?;
        let value: Value = CopepodClient::handle_response_pub(resp).await?;
        serde_json::from_value(value).map_err(CopepodError::from)
    }

    /// Download a file from a record.
    pub async fn download_file(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        record_id: &str,
        filename: &str,
    ) -> Result<Bytes> {
        let path =
            route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/files/{collection}/{record_id}/{filename}",
            org_id,
            app_id,
            collection,
            record_id, filename);
        let resp = self.auth_request(Method::GET, &path).await?.send().await?;

        if resp.status().is_success() {
            Ok(resp.bytes().await?)
        } else {
            let status = resp.status();
            let body: Value = resp.json().await.unwrap_or_default();
            Err(CopepodError::Api {
                status: status.as_u16(),
                code: body.get("code").and_then(|v| v.as_str()).map(String::from),
                message: body
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Download failed")
                    .to_string(),
            })
        }
    }

    /// Download an image variant from a record using Copepod transform params.
    pub async fn download_file_transformed(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        record_id: &str,
        filename: &str,
        transform: &ImageTransformRequest,
    ) -> Result<Bytes> {
        let mut path =
            route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/files/{collection}/{record_id}/{filename}",
            org_id,
            app_id,
            collection,
            record_id, filename);
        let query = transform.to_query_string();
        if !query.is_empty() {
            path.push('?');
            path.push_str(&query);
        }
        let resp = self.auth_request(Method::GET, &path).await?.send().await?;

        if resp.status().is_success() {
            Ok(resp.bytes().await?)
        } else {
            let status = resp.status();
            let body: Value = resp.json().await.unwrap_or_default();
            Err(CopepodError::Api {
                status: status.as_u16(),
                code: body.get("code").and_then(|v| v.as_str()).map(String::from),
                message: body
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Download failed")
                    .to_string(),
            })
        }
    }

    /// Delete a file from a record.
    pub async fn delete_file(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        record_id: &str,
        filename: &str,
    ) -> Result<()> {
        let path =
            route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/files/{collection}/{record_id}/{filename}",
            org_id,
            app_id,
            collection,
            record_id, filename);
        self.delete(&path).await
    }
}
