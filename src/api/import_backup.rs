use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{
    AppBackupHealth, AppBackupPolicy, BackupDestinationsResponse, BackupStatus,
    ImportDiscoverResponse, ImportExecuteRequest, ImportExecuteResponse,
};

impl CopepodClient {
    /// Upload a SQLite file and discover its tables.
    ///
    /// The file is sent as the raw request body (max 100 MiB). The response carries an
    /// opaque `import_id` for [`import_execute`](Self::import_execute).
    pub async fn import_discover(
        &self,
        org_id: &str,
        app_id: &str,
        file: Vec<u8>,
    ) -> Result<ImportDiscoverResponse> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/import/discover",
            org_id,
            app_id
        );
        let resp = self
            .auth_request(reqwest::Method::POST, &path)
            .await?
            .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
            .body(file)
            .send()
            .await?;
        Self::handle_response_pub(resp).await
    }

    /// Execute an import of a file previously uploaded with `import_discover`.
    pub async fn import_execute(
        &self,
        org_id: &str,
        app_id: &str,
        body: &ImportExecuteRequest,
    ) -> Result<ImportExecuteResponse> {
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/import/execute",
                org_id,
                app_id
            ),
            body,
        )
        .await
    }

    /// Create a backup of an app.
    pub async fn create_backup(
        &self,
        org_id: &str,
        app_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<serde_json::Value> {
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/backup",
                org_id,
                app_id
            ),
            body,
        )
        .await
    }

    /// List available backups for an app.
    pub async fn list_backups(&self, org_id: &str, app_id: &str) -> Result<BackupStatus> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/backups",
            org_id,
            app_id
        ))
        .await
    }

    /// Read the recurring backup protection policy for an app.
    pub async fn get_backup_policy(&self, org_id: &str, app_id: &str) -> Result<AppBackupPolicy> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/backup-policy",
            org_id,
            app_id
        ))
        .await
    }

    /// Replace the recurring backup protection policy for an app.
    pub async fn update_backup_policy(
        &self,
        org_id: &str,
        app_id: &str,
        body: &AppBackupPolicy,
    ) -> Result<AppBackupPolicy> {
        self.patch(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/backup-policy",
                org_id,
                app_id
            ),
            body,
        )
        .await
    }

    /// Read exact-destination recovery protection health for an app.
    pub async fn get_backup_health(&self, org_id: &str, app_id: &str) -> Result<AppBackupHealth> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/backup-health",
            org_id,
            app_id
        ))
        .await
    }

    /// Restore an app from a backup.
    pub async fn restore_backup(
        &self,
        org_id: &str,
        app_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<serde_json::Value> {
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/restore",
                org_id,
                app_id
            ),
            body,
        )
        .await
    }

    /// Get backup destinations configuration.
    pub async fn get_backup_destinations(&self) -> Result<BackupDestinationsResponse> {
        self.get("api/platform/backups/destinations").await
    }

    /// Update backup destinations configuration.
    pub async fn set_backup_destinations(
        &self,
        body: &impl serde::Serialize,
    ) -> Result<BackupDestinationsResponse> {
        self.put("api/platform/backups/destinations", body).await
    }
}
