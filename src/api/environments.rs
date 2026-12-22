use crate::api::path::{route, with_query};
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{AppEnv, ConfigEntry, ListResult};

impl CopepodClient {
    /// List environments for an app.
    pub async fn list_envs(&self, app_id: &str) -> Result<ListResult<AppEnv>> {
        self.get(&route!("api/platform/apps/{app_id}/envs", app_id))
            .await
    }

    /// Create a new environment.
    pub async fn create_env(&self, app_id: &str, body: &impl serde::Serialize) -> Result<AppEnv> {
        self.post(&route!("api/platform/apps/{app_id}/envs", app_id), body)
            .await
    }

    /// Delete an environment.
    pub async fn delete_env(&self, app_id: &str, env_id: &str) -> Result<()> {
        self.delete(&route!(
            "api/platform/apps/{app_id}/envs/{env_id}",
            app_id,
            env_id
        ))
        .await
    }

    /// Get remote config entries for an app.
    pub async fn get_config(&self, app_id: &str) -> Result<ListResult<ConfigEntry>> {
        self.get(&route!("api/platform/apps/{app_id}/config", app_id))
            .await
    }

    /// Set a config entry.
    pub async fn set_config(
        &self,
        app_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<ConfigEntry> {
        self.put(&route!("api/platform/apps/{app_id}/config", app_id), body)
            .await
    }

    /// Delete the config entry `key` of an environment; `env` is `production` when `None`.
    pub async fn delete_config_entry(
        &self,
        app_id: &str,
        key: &str,
        env: Option<&str>,
    ) -> Result<()> {
        let mut query = vec![("key", key)];
        if let Some(env) = env {
            query.push(("env", env));
        }
        let path = route!("api/platform/apps/{app_id}/config", app_id);
        self.delete(&with_query(path, &query)).await
    }

    /// Sends no key, which the server refuses with 400.
    #[deprecated(note = "the server deletes one key at a time; use `delete_config_entry`")]
    pub async fn delete_config(&self, app_id: &str) -> Result<()> {
        self.delete(&route!("api/platform/apps/{app_id}/config", app_id))
            .await
    }
}
