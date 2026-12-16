//! Discarding, publishing, versions and the end of an entry (copepod `docs/api-integration-reference.md`,
//! "Content"; reference §7 "What each action does").
//!
//! None of these is retried by the SDK: a retry after a lost answer would publish or
//! duplicate twice.

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use reqwest::Method;
use serde_json::json;

use super::content::entry_path;
use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};
use crate::models::{
    ContentEntry, ContentPublishRequest, ContentVersion, ContentVersionSummary, ItemsResponse,
};

/// A scheduled time must be at least one minute ahead. The 366-day limit is the server's:
/// a client clock can be wrong.
fn check_schedule_time(at: Option<DateTime<Utc>>) -> Result<()> {
    if at.is_some_and(|at| at < Utc::now() + TimeDelta::minutes(1)) {
        return Err(CopepodError::InvalidArgument(
            "at must be at least one minute in the future".into(),
        ));
    }
    Ok(())
}

fn version_number(version: u32) -> Result<u32> {
    if version == 0 {
        return Err(CopepodError::InvalidArgument(
            "version numbers start at 1".into(),
        ));
    }
    Ok(version)
}

fn version_path(org_id: &str, app_id: &str, entry_id: &str, version: u32) -> Result<String> {
    Ok(route!(
        "{entry}/versions/{n}";
        entry = entry_path(org_id, app_id, entry_id)?,
        n = version_number(version)?
    ))
}

impl CopepodClient {
    /// Throw the draft away, keeping the last published values
    /// (`DELETE …/content/entries/{id}/draft?rev=`, `content:write`).
    ///
    /// Errors: 409 `content_revision_conflict`, `content_never_published` (delete the entry
    /// instead) or `content_scheduled`.
    pub async fn discard_content_draft(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
        rev: i64,
    ) -> Result<ContentEntry> {
        let path = format!("{}/draft", entry_path(org_id, app_id, entry_id)?);
        let request = self.content_request(Method::DELETE, &path).await?;
        let request = request.query(&[("rev", rev.to_string())]);
        CopepodClient::handle_response_pub(request.send().await?).await
    }

    /// Publish an entry now, or at `request.at`
    /// (`POST …/content/entries/{id}/publish`, `content:publish`).
    ///
    /// Publishing later locks the entry until the time or a cancel. Errors: 409
    /// `content_revision_conflict`, `content_scheduled`, `content_slug_taken` or
    /// `content_nothing_to_publish`, 422 `content_invalid`.
    pub async fn publish_content_entry(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
        request: &ContentPublishRequest,
    ) -> Result<ContentEntry> {
        let path = format!("{}/publish", entry_path(org_id, app_id, entry_id)?);
        check_schedule_time(request.at)?;
        self.content_json(Method::POST, &path, Some(request)).await
    }

    /// Cancel a waiting publish or take-down
    /// (`DELETE …/content/entries/{id}/schedule?rev=`, `content:publish`).
    ///
    /// Errors: 409 `content_revision_conflict`.
    pub async fn cancel_content_schedule(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
        rev: i64,
    ) -> Result<ContentEntry> {
        let path = format!("{}/schedule", entry_path(org_id, app_id, entry_id)?);
        let request = self.content_request(Method::DELETE, &path).await?;
        let request = request.query(&[("rev", rev.to_string())]);
        CopepodClient::handle_response_pub(request.send().await?).await
    }

    /// Take an entry off the website now, or at `at`
    /// (`POST …/content/entries/{id}/unpublish`, `content:publish`). The entry, its draft and
    /// its versions stay.
    ///
    /// Errors: 409 `content_revision_conflict` or `content_scheduled`.
    pub async fn unpublish_content_entry(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
        rev: i64,
        at: Option<DateTime<Utc>>,
    ) -> Result<ContentEntry> {
        let path = format!("{}/unpublish", entry_path(org_id, app_id, entry_id)?);
        check_schedule_time(at)?;
        let mut body = json!({ "rev": rev });
        if let Some(at) = at {
            body["at"] = json!(at.to_rfc3339_opts(SecondsFormat::Secs, true));
        }
        self.content_json(Method::POST, &path, Some(&body)).await
    }

    /// Copy an entry as a new draft (`POST …/content/entries/{id}/duplicate`, `content:write`).
    /// The copy's slug gets `-copy` and its title ` (copy)`.
    ///
    /// Errors: 404 `content_entry_not_found`, 409 `content_single_exists`.
    pub async fn duplicate_content_entry(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
    ) -> Result<ContentEntry> {
        let path = format!("{}/duplicate", entry_path(org_id, app_id, entry_id)?);
        self.content_json(Method::POST, &path, None::<&()>).await
    }

    /// Delete an entry that is not live, with its versions
    /// (`DELETE …/content/entries/{id}?rev=`, `content:write`).
    ///
    /// Errors: 409 `content_revision_conflict` or `content_entry_live`.
    pub async fn delete_content_entry(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
        rev: i64,
    ) -> Result<()> {
        let path = entry_path(org_id, app_id, entry_id)?;
        let request = self.content_request(Method::DELETE, &path).await?;
        let request = request.query(&[("rev", rev.to_string())]);
        CopepodClient::handle_empty_response(request.send().await?).await
    }

    /// The published versions of an entry, newest first
    /// (`GET …/content/entries/{id}/versions`, `content:write`).
    ///
    /// Errors: 404 `content_entry_not_found`.
    pub async fn list_content_versions(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
    ) -> Result<ItemsResponse<ContentVersionSummary>> {
        let path = format!("{}/versions", entry_path(org_id, app_id, entry_id)?);
        self.content_json(Method::GET, &path, None::<&()>).await
    }

    /// One version with its values (`GET …/content/entries/{id}/versions/{n}`,
    /// `content:write`).
    ///
    /// Errors: 404 `content_entry_not_found` (unknown entry or version).
    pub async fn get_content_version(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
        version: u32,
    ) -> Result<ContentVersion> {
        let path = version_path(org_id, app_id, entry_id, version)?;
        self.content_json(Method::GET, &path, None::<&()>).await
    }

    /// Copy a version into the draft; nothing goes live
    /// (`POST …/content/entries/{id}/versions/{n}/restore`, `content:publish`).
    ///
    /// Errors: 404 `content_entry_not_found`, 409 `content_revision_conflict` or
    /// `content_scheduled`.
    pub async fn restore_content_version(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
        version: u32,
        rev: i64,
    ) -> Result<ContentEntry> {
        let path = format!(
            "{}/restore",
            version_path(org_id, app_id, entry_id, version)?
        );
        let body = json!({ "rev": rev });
        self.content_json(Method::POST, &path, Some(&body)).await
    }
}
