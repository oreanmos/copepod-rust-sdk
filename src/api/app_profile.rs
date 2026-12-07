//! The signed-in app user's own record and display name.

use super::spaces::{base, validate_id};
use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::AppProfile;

impl CopepodClient {
    /// Read the caller's own auth record (`GET auth/{collection}/me`, app-user
    /// bearer). Credentials and the collection's hidden fields are never in it.
    /// The server answers 401 for a missing or foreign token, an API key, or a
    /// collection that does not hold the caller.
    pub async fn app_auth_me(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
    ) -> Result<serde_json::Value> {
        validate_id("collection", collection)?;
        self.get(&route!("{base}/auth/{collection}/me", collection; base = base(org_id, app_id)?))
            .await
    }

    /// Read the caller's name (`GET auth/{collection}/me/profile`, app-user bearer).
    pub async fn get_my_profile(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
    ) -> Result<AppProfile> {
        validate_id("collection", collection)?;
        self.get(&profile_path(org_id, app_id, collection)?).await
    }

    /// Change the caller's name (`PATCH auth/{collection}/me/profile`); `None`
    /// clears it. 422 `name_invalid` for a bad name, 403 `name_readonly` when
    /// the name cannot be changed, 413 for an oversized body.
    pub async fn update_my_profile(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        name: Option<&str>,
    ) -> Result<AppProfile> {
        validate_id("collection", collection)?;
        self.patch(
            &profile_path(org_id, app_id, collection)?,
            &serde_json::json!({ "name": name }),
        )
        .await
    }
}

fn profile_path(org_id: &str, app_id: &str, collection: &str) -> Result<String> {
    Ok(route!("{base}/auth/{collection}/me/profile", collection; base = base(org_id, app_id)?))
}
