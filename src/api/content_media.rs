//! The content media library (copepod `docs/api-integration-reference.md`, "Content").
//! Admin routes: an organisation admin's session or an API key with `content:write`.

use bytes::Bytes;
use reqwest::multipart::{Form, Part};
use reqwest::Method;

use super::content::content_base;
use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};
use crate::models::{
    ContentMedia, ContentMediaDetail, ContentMediaList, ContentMediaQuery, ContentMediaUpdate,
};

/// Largest upload the server accepts (reference §12).
const MAX_MEDIA_BYTES: usize = 25 * 1024 * 1024;

fn invalid<T>(message: &str) -> Result<T> {
    Err(CopepodError::InvalidArgument(message.into()))
}

fn media_path(org_id: &str, app_id: &str, media_id: &str) -> Result<String> {
    Ok(route!(
        "{base}/media/{media_id}",
        media_id;
        base = content_base(org_id, app_id)?
    ))
}

/// A multipart form with the file, refusing what the server would refuse anyway. The full
/// list of allowed types is the server's (415 `content_media_type`).
fn file_form(bytes: Vec<u8>, filename: &str, mime: &str) -> Result<Form> {
    if bytes.is_empty() {
        return invalid("the file is empty");
    }
    if bytes.len() > MAX_MEDIA_BYTES {
        return invalid("the file is over 25 MB");
    }
    if filename.trim().is_empty() {
        return invalid("filename must not be empty");
    }
    let essence = mime.split(';').next().unwrap_or_default().trim();
    if essence.eq_ignore_ascii_case("image/svg+xml") {
        return invalid("SVG files are not accepted");
    }
    let part = Part::bytes(bytes)
        .file_name(filename.to_string())
        .mime_str(mime)
        .map_err(|_| CopepodError::InvalidArgument("mime is not a valid media type".into()))?;
    Ok(Form::new().part("file", part))
}

fn media_query(query: &ContentMediaQuery) -> Result<Vec<(&'static str, String)>> {
    if query.per_page.is_some_and(|n| n > 100) {
        return invalid("per_page must be at most 100");
    }
    let params = [
        ("q", query.q.clone()),
        ("filter", query.filter.clone()),
        ("page", query.page.map(|n| n.to_string())),
        ("per_page", query.per_page.map(|n| n.to_string())),
    ];
    Ok(params
        .into_iter()
        .filter_map(|(name, value)| Some((name, value?)))
        .collect())
}

impl CopepodClient {
    /// List the media library with the counts per filter (`GET …/content/media`,
    /// `content:write`). `per_page` is at most 100.
    ///
    /// Errors: 401 without credentials, 403 without the scope.
    pub async fn list_content_media(
        &self,
        org_id: &str,
        app_id: &str,
        query: &ContentMediaQuery,
    ) -> Result<ContentMediaList> {
        let path = format!("{}/media", content_base(org_id, app_id)?);
        let params = media_query(query)?;
        let mut request = self.content_request(Method::GET, &path).await?;
        if !params.is_empty() {
            request = request.query(&params);
        }
        CopepodClient::handle_response_pub(request.send().await?).await
    }

    /// Upload a picture or PDF of at most 25 MB (`POST …/content/media`, `content:write`).
    ///
    /// SVG is refused before sending. Errors: 413 `content_too_large`, 415
    /// `content_media_type`.
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_content_media(
        &self,
        org_id: &str,
        app_id: &str,
        bytes: Vec<u8>,
        filename: &str,
        mime: &str,
        alt: Option<&str>,
        caption: Option<&str>,
    ) -> Result<ContentMedia> {
        let path = format!("{}/media", content_base(org_id, app_id)?);
        let mut form = file_form(bytes, filename, mime)?;
        if let Some(alt) = alt {
            form = form.text("alt", alt.to_string());
        }
        if let Some(caption) = caption {
            form = form.text("caption", caption.to_string());
        }
        let request = self.content_request(Method::POST, &path).await?;
        CopepodClient::handle_response_pub(request.multipart(form).send().await?).await
    }

    /// Read one file and where it is used (`GET …/content/media/{id}`, `content:write`).
    ///
    /// Errors: 404 `content_media_not_found`.
    pub async fn get_content_media(
        &self,
        org_id: &str,
        app_id: &str,
        media_id: &str,
    ) -> Result<ContentMediaDetail> {
        let path = media_path(org_id, app_id, media_id)?;
        self.content_json(Method::GET, &path, None::<&()>).await
    }

    /// Change the description or caption (`PATCH …/content/media/{id}`, `content:write`).
    ///
    /// Errors: 404 `content_media_not_found`.
    pub async fn update_content_media(
        &self,
        org_id: &str,
        app_id: &str,
        media_id: &str,
        update: &ContentMediaUpdate,
    ) -> Result<ContentMedia> {
        let path = media_path(org_id, app_id, media_id)?;
        self.content_json(Method::PATCH, &path, Some(update)).await
    }

    /// Replace the file, raising its `rev` and URL (`PUT …/content/media/{id}/file`,
    /// `content:write`). A picture may only be replaced by a picture, a PDF by a PDF.
    ///
    /// Errors: 404 `content_media_not_found`, 409 `content_revision_conflict`, 413
    /// `content_too_large`, 415 `content_media_type`.
    pub async fn replace_content_media_file(
        &self,
        org_id: &str,
        app_id: &str,
        media_id: &str,
        bytes: Vec<u8>,
        filename: &str,
        mime: &str,
    ) -> Result<ContentMedia> {
        let path = format!("{}/file", media_path(org_id, app_id, media_id)?);
        let form = file_form(bytes, filename, mime)?;
        let request = self.content_request(Method::PUT, &path).await?;
        CopepodClient::handle_response_pub(request.multipart(form).send().await?).await
    }

    /// Delete a file that nothing uses (`DELETE …/content/media/{id}`, `content:write`).
    ///
    /// Errors: 409 `content_media_in_use`, with `used_in` in the details.
    pub async fn delete_content_media(
        &self,
        org_id: &str,
        app_id: &str,
        media_id: &str,
    ) -> Result<()> {
        let path = media_path(org_id, app_id, media_id)?;
        let request = self.content_request(Method::DELETE, &path).await?;
        CopepodClient::handle_empty_response(request.send().await?).await
    }

    /// The bytes of a file, private or not, optionally resized to `width`
    /// (`GET …/content/media/{id}/view`, `content:write`).
    ///
    /// Errors: 404 `content_media_not_found`.
    pub async fn view_content_media(
        &self,
        org_id: &str,
        app_id: &str,
        media_id: &str,
        width: Option<u32>,
    ) -> Result<Bytes> {
        let path = format!("{}/view", media_path(org_id, app_id, media_id)?);
        let mut request = self.content_request(Method::GET, &path).await?;
        if let Some(width) = width {
            request = request.query(&[("width", width.to_string())]);
        }
        let response = request.send().await?;
        if !response.status().is_success() {
            return Err(CopepodClient::error_from_response(response).await);
        }
        Ok(response.bytes().await?)
    }
}
