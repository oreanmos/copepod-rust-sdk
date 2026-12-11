use crate::api::path::{route, with_query};
use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};
use crate::models::{
    ApiKey, ApiKeyCreate, ApiKeyCreated, App, ListResult, RotateApiKeyRequest, RotateApiKeyResponse,
};

/// Grace window of the old key after a rotation, in hours: 1..=168 (the
/// server's range; default 24).
const MIN_GRACE_HOURS: u32 = 1;
const MAX_GRACE_HOURS: u32 = 168;

impl CopepodClient {
    /// List all apps in an organization.
    pub async fn list_apps(&self, org_id: &str) -> Result<ListResult<App>> {
        self.get(&route!("api/platform/orgs/{org_id}/apps", org_id))
            .await
    }

    /// Get an app by ID.
    pub async fn get_app(&self, org_id: &str, app_id: &str) -> Result<App> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}",
            org_id,
            app_id
        ))
        .await
    }

    /// Create a new app.
    pub async fn create_app(&self, org_id: &str, body: &impl serde::Serialize) -> Result<App> {
        self.post(&route!("api/platform/orgs/{org_id}/apps", org_id), body)
            .await
    }

    /// Update an app.
    pub async fn update_app(
        &self,
        org_id: &str,
        app_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<App> {
        self.patch(
            &route!("api/platform/orgs/{org_id}/apps/{app_id}", org_id, app_id),
            body,
        )
        .await
    }

    /// Turn anonymous commons reads on or off for the whole app (the master
    /// switch, `PATCH apps/{id} {"settings":{"anonymous_commons_enabled":..}}`,
    /// org member or admin as for any app update).
    ///
    /// `Some(false)` closes every anonymous commons door (404
    /// `space_not_found`) and stops file links already issued (401); `Some(true)`
    /// restores what owners had open; `None` clears the setting back to the
    /// default (on). Other settings keys are kept (the server merges). The
    /// answer is the updated app: read it with [`App::anonymous_commons_enabled`].
    pub async fn set_anonymous_commons_enabled(
        &self,
        org_id: &str,
        app_id: &str,
        enabled: Option<bool>,
    ) -> Result<App> {
        self.update_app(
            org_id,
            app_id,
            &serde_json::json!({ "settings": { "anonymous_commons_enabled": enabled } }),
        )
        .await
    }

    /// Delete an app.
    pub async fn delete_app(&self, org_id: &str, app_id: &str) -> Result<()> {
        self.delete(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}",
            org_id,
            app_id
        ))
        .await
    }

    /// List API keys for an app.
    pub async fn list_api_keys(&self, org_id: &str, app_id: &str) -> Result<Vec<ApiKey>> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/api-keys",
            org_id,
            app_id
        ))
        .await
    }

    /// Create a new API key and return its one-time secret.
    ///
    /// Empty scopes are intentionally deny-by-default; grant every required
    /// operation explicitly with [`ApiKeyCreate::with_scope`].
    pub async fn create_api_key(
        &self,
        org_id: &str,
        app_id: &str,
        body: &ApiKeyCreate,
    ) -> Result<ApiKeyCreated> {
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/api-keys",
                org_id,
                app_id
            ),
            body,
        )
        .await
    }

    /// Compatibility alias for [`Self::create_api_key`].
    pub async fn create_api_key_with_secret(
        &self,
        org_id: &str,
        app_id: &str,
        body: &ApiKeyCreate,
    ) -> Result<ApiKeyCreated> {
        self.create_api_key(org_id, app_id, body).await
    }

    /// Revoke an API key.
    ///
    /// A key bound to deployment env vars is refused with `409 api_key_bound`;
    /// use [`Self::revoke_api_key_forced`] to revoke it anyway.
    pub async fn revoke_api_key(&self, org_id: &str, app_id: &str, key_id: &str) -> Result<()> {
        self.delete(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/api-keys/{key_id}",
            org_id,
            app_id,
            key_id
        ))
        .await
    }

    /// Revoke an API key even when it is bound to deployment env vars
    /// (`DELETE .../api-keys/{key_id}?force=true`). The bindings stay in place
    /// but stop authenticating; without `force` the server answers
    /// `409 api_key_bound`.
    pub async fn revoke_api_key_forced(
        &self,
        org_id: &str,
        app_id: &str,
        key_id: &str,
    ) -> Result<()> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/api-keys/{key_id}",
            org_id,
            app_id,
            key_id
        );
        self.delete(&with_query(path, &[("force", "true")])).await
    }

    /// Rotate an API key (`POST .../api-keys/{key_id}/rotate`, bearer auth).
    ///
    /// The answer carries the NEW key's secret, shown only once, and
    /// `old_key_expires_at`: until then both keys work (the grace window,
    /// `grace_hours`, 1..=168, default 24 — values outside the range are
    /// refused with [`CopepodError::InvalidArgument`] before any request).
    /// Deployments whose env was bound to the old key are re-applied and listed
    /// in `redeployed`. A revoked, expired or already-rotated key answers
    /// `409 key_not_rotatable`.
    pub async fn rotate_api_key(
        &self,
        org_id: &str,
        app_id: &str,
        key_id: &str,
        body: &RotateApiKeyRequest,
    ) -> Result<RotateApiKeyResponse> {
        if let Some(grace_hours) = body.grace_hours {
            if !(MIN_GRACE_HOURS..=MAX_GRACE_HOURS).contains(&grace_hours) {
                return Err(CopepodError::InvalidArgument(format!(
                    "grace_hours must be in {MIN_GRACE_HOURS}..={MAX_GRACE_HOURS}, got {grace_hours}"
                )));
            }
        }
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/api-keys/{key_id}/rotate",
                org_id,
                app_id,
                key_id
            ),
            body,
        )
        .await
    }

    /// Update allowed origins for an app.
    pub async fn update_allowed_origins(
        &self,
        org_id: &str,
        app_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<App> {
        self.patch(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/allowed-origins",
                org_id,
                app_id
            ),
            body,
        )
        .await
    }
}
