//! Content types, entries and website settings (copepod
//! `docs/api-integration-reference.md`, "Content"). Discarding, publishing and versions are
//! in `content_versions`. Admin routes: an organisation admin's session or an API key with
//! `content:*` scopes.

use reqwest::Method;
use serde_json::{json, Value};

use super::spaces::base;
use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};
use crate::models::{
    ContentEntriesQuery, ContentEntry, ContentEntryList, ContentSettings, ContentSettingsUpdate,
    ContentTypeInfo, ContentTypeInput, ContentTypePutResult, ContentTypeSummary,
    ContentWebhookTest, ItemsResponse,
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

pub(crate) fn entry_path(org_id: &str, app_id: &str, entry_id: &str) -> Result<String> {
    Ok(route!(
        "{base}/entries/{entry_id}",
        entry_id;
        base = content_base(org_id, app_id)?
    ))
}

/// An `Idempotency-Key`: 1 to 160 of `A-Z a-z 0-9 _ . : -` (reference §7).
fn validate_idempotency_key(key: &str) -> Result<()> {
    let ok = (1..=160).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'));
    if !ok {
        return Err(CopepodError::InvalidArgument(
            "Idempotency-Key must be 1 to 160 characters of letters, digits, '_', '.', ':' or '-'"
                .into(),
        ));
    }
    Ok(())
}

fn entry_query(query: &ContentEntriesQuery) -> Result<Vec<(&'static str, String)>> {
    if query.per_page.is_some_and(|n| n > 100) {
        return Err(CopepodError::InvalidArgument(
            "per_page must be at most 100".into(),
        ));
    }
    let params = [
        ("status", query.status.clone()),
        ("q", query.q.clone()),
        ("page", query.page.map(|n| n.to_string())),
        ("per_page", query.per_page.map(|n| n.to_string())),
        ("sort", query.sort.clone()),
    ];
    Ok(params
        .into_iter()
        .filter_map(|(name, value)| Some((name, value?)))
        .collect())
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

    /// List the entries of a type with the counts per state
    /// (`GET …/content/types/{type}/entries`, `content:write`). `per_page` is at most 100.
    ///
    /// Errors: 404 `content_type_not_found`.
    pub async fn list_content_entries(
        &self,
        org_id: &str,
        app_id: &str,
        type_name: &str,
        query: &ContentEntriesQuery,
    ) -> Result<ContentEntryList> {
        let path = format!("{}/entries", type_path(org_id, app_id, type_name)?);
        let params = entry_query(query)?;
        let mut request = self.content_request(Method::GET, &path).await?;
        if !params.is_empty() {
            request = request.query(&params);
        }
        CopepodClient::handle_response_pub(request.send().await?).await
    }

    /// Create a draft entry (`POST …/content/types/{type}/entries`, `content:write`).
    ///
    /// With an `idempotency_key` (1 to 160 characters of letters, digits, `_`, `.`, `:`, `-`)
    /// the same key within 24 hours returns the same entry. Errors: 404
    /// `content_type_not_found`, 409 `content_single_exists`, 413 `content_too_large`.
    pub async fn create_content_entry(
        &self,
        org_id: &str,
        app_id: &str,
        type_name: &str,
        data: &Value,
        idempotency_key: Option<&str>,
    ) -> Result<ContentEntry> {
        let path = format!("{}/entries", type_path(org_id, app_id, type_name)?);
        if let Some(key) = idempotency_key {
            validate_idempotency_key(key)?;
        }
        let mut request = self.content_request(Method::POST, &path).await?;
        if let Some(key) = idempotency_key {
            request = request.header("Idempotency-Key", key);
        }
        let request = request.json(&json!({ "data": data }));
        CopepodClient::handle_response_pub(request.send().await?).await
    }

    /// Read one entry with its draft, live version, problems and warnings
    /// (`GET …/content/entries/{id}`, `content:write`).
    ///
    /// Errors: 404 `content_entry_not_found`.
    pub async fn get_content_entry(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
    ) -> Result<ContentEntry> {
        let path = entry_path(org_id, app_id, entry_id)?;
        self.content_json(Method::GET, &path, None::<&()>).await
    }

    /// Replace the draft of an entry (`PUT …/content/entries/{id}/draft`, `content:write`).
    ///
    /// `data` is the whole draft, not a patch. `rev` is the one you read. The draft may be
    /// incomplete. Errors: 409 `content_revision_conflict` or `content_scheduled`, 413
    /// `content_too_large`.
    pub async fn save_content_draft(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
        rev: i64,
        data: &Value,
    ) -> Result<ContentEntry> {
        let path = format!("{}/draft", entry_path(org_id, app_id, entry_id)?);
        let body = json!({ "rev": rev, "data": data });
        self.content_json(Method::PUT, &path, Some(&body)).await
    }

    /// Read the website settings (`GET …/content/settings`, `content:manage`). The
    /// `webhook_secret` is never in this answer. Errors: 403 without the scope.
    pub async fn get_content_settings(
        &self,
        org_id: &str,
        app_id: &str,
    ) -> Result<ContentSettings> {
        let path = format!("{}/settings", content_base(org_id, app_id)?);
        self.content_json(Method::GET, &path, None::<&()>).await
    }

    /// Save the website settings (`PUT …/content/settings`, `content:manage`).
    ///
    /// When this first creates the webhook, the answer holds `webhook_secret` **once**: store
    /// it straight away. Errors: 400 `content_bad_settings`.
    pub async fn put_content_settings(
        &self,
        org_id: &str,
        app_id: &str,
        update: &ContentSettingsUpdate,
    ) -> Result<ContentSettings> {
        let path = format!("{}/settings", content_base(org_id, app_id)?);
        self.content_json(Method::PUT, &path, Some(update)).await
    }

    /// Send a test event to the website's webhook
    /// (`POST …/content/settings/test-webhook`, `content:manage`).
    ///
    /// Errors: 409 `content_bad_settings` when no webhook is set.
    pub async fn test_content_webhook(
        &self,
        org_id: &str,
        app_id: &str,
    ) -> Result<ContentWebhookTest> {
        let path = format!("{}/settings/test-webhook", content_base(org_id, app_id)?);
        self.content_json(Method::POST, &path, None::<&()>).await
    }
}
