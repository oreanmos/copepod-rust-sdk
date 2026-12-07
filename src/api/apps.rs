use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{ApiKey, ApiKeyCreate, ApiKeyCreated, App, ListResult};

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
    pub async fn revoke_api_key(&self, org_id: &str, app_id: &str, key_id: &str) -> Result<()> {
        self.delete(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/api-keys/{key_id}",
            org_id,
            app_id,
            key_id
        ))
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
