//! Content types, entry drafts and website settings (copepod
//! `docs/api-integration-reference.md`, "Content"). Publishing and versions are in
//! `content_versions`. Admin routes: an organisation admin's session or an API key with
//! `content:*` scopes.

use reqwest::Method;

use super::spaces::base;
use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};
use crate::models::{
    ContentTypeInfo, ContentTypeInput, ContentTypePutResult, ContentTypeSummary, ItemsResponse,
};

pub(crate) fn content_base(org_id: &str, app_id: &str) -> Result<String> {
    Ok(route!("{base}/content"; base = base(org_id, app_id)?))
}

/// A type name as the server accepts it: `^[a-z][a-z0-9_]{0,39}$` (reference §3).
fn type_segment(type_name: &str) -> Result<&str> {
    let mut bytes = type_name.bytes();
    let ok = type_name.len() <= 40
        && bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if !ok {
        return Err(CopepodError::InvalidArgument(
            "type_name must be 1 to 40 lowercase letters, digits or '_', starting with a letter"
                .into(),
        ));
    }
    Ok(type_name)
}

fn type_path(org_id: &str, app_id: &str, type_name: &str) -> Result<String> {
    Ok(route!(
        "{base}/types/{name}";
        base = content_base(org_id, app_id)?,
        name = type_segment(type_name)?
    ))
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

    /// Read one content type with its fields (`GET …/content/types/{type}`, `content:write`).
    ///
    /// Errors: 404 `content_type_not_found`.
    pub async fn get_content_type(
        &self,
        org_id: &str,
        app_id: &str,
        type_name: &str,
    ) -> Result<ContentTypeInfo> {
        let path = type_path(org_id, app_id, type_name)?;
        self.content_json(Method::GET, &path, None::<&()>).await
    }

    /// Create or change a content type (`PUT …/content/types/{type}`, `content:manage`).
    ///
    /// With `dry_run` the server only reports the changes. Errors: 400 `content_bad_type`,
    /// 409 `content_type_destructive` (send `allow_destructive`), 409
    /// `content_type_managed_by_code`.
    pub async fn put_content_type(
        &self,
        org_id: &str,
        app_id: &str,
        type_name: &str,
        input: &ContentTypeInput,
        dry_run: bool,
    ) -> Result<ContentTypePutResult> {
        let path = type_path(org_id, app_id, type_name)?;
        let mut request = self.content_request(Method::PUT, &path).await?.json(input);
        if dry_run {
            request = request.query(&[("dry_run", "true")]);
        }
        CopepodClient::handle_response_pub(request.send().await?).await
    }

    /// Hand a code-managed type back to the dashboard
    /// (`POST …/content/types/{type}/manage-here`).
    ///
    /// A signed-in organisation admin only: the server refuses an API key, so without a
    /// dashboard session this fails with [`CopepodError::Auth`] and nothing is sent.
    /// Errors: 404 `content_type_not_found`.
    pub async fn manage_content_type_here(
        &self,
        org_id: &str,
        app_id: &str,
        type_name: &str,
    ) -> Result<ContentTypeInfo> {
        let path = format!("{}/manage-here", type_path(org_id, app_id, type_name)?);
        if !self.has_dashboard_session().await {
            return Err(CopepodError::Auth(
                "managing a type here needs a dashboard sign-in".into(),
            ));
        }
        let request = self.auth_request(Method::POST, &path).await?;
        CopepodClient::handle_response_pub(request.send().await?).await
    }

    /// Delete a type that has no entries (`DELETE …/content/types/{type}`, `content:manage`).
    ///
    /// Errors: 404 `content_type_not_found`, 409 `content_type_in_use`.
    pub async fn delete_content_type(
        &self,
        org_id: &str,
        app_id: &str,
        type_name: &str,
    ) -> Result<()> {
        let path = type_path(org_id, app_id, type_name)?;
        let request = self.content_request(Method::DELETE, &path).await?;
        CopepodClient::handle_empty_response(request.send().await?).await
    }
}
