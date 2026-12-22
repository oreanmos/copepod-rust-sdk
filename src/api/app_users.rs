use serde_json::Value;

use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{ItemsResponse, ListResult, User};

/// One app user as the server sends it, with roles, stats and achievements around it.
#[derive(serde::Deserialize)]
struct AppUserAnswer {
    user: User,
}

impl CopepodClient {
    /// List users of an app.
    pub async fn list_app_users(&self, org_id: &str, app_id: &str) -> Result<ListResult<User>> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/app-users",
            org_id,
            app_id
        ))
        .await
    }

    /// Get an app user by ID.
    pub async fn get_app_user(&self, org_id: &str, app_id: &str, user_id: &str) -> Result<User> {
        let answer: AppUserAnswer = self
            .get(&route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/app-users/{user_id}",
                org_id,
                app_id,
                user_id
            ))
            .await?;
        Ok(answer.user)
    }

    /// Get statistics for an app user.
    pub async fn get_user_stats(&self, org_id: &str, app_id: &str, user_id: &str) -> Result<Value> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/app-users/{user_id}/stats",
            org_id,
            app_id,
            user_id
        ))
        .await
    }

    /// Get achievements for an app user.
    pub async fn get_user_achievements(
        &self,
        org_id: &str,
        app_id: &str,
        user_id: &str,
    ) -> Result<Value> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/app-users/{user_id}/achievements",
            org_id,
            app_id,
            user_id
        ))
        .await
    }

    /// List all achievements for an app.
    pub async fn list_achievements(&self, org_id: &str, app_id: &str) -> Result<Vec<Value>> {
        let list: ItemsResponse<Value> = self
            .get(&route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/achievements",
                org_id,
                app_id
            ))
            .await?;
        Ok(list.items)
    }

    /// Create an achievement.
    pub async fn create_achievement(
        &self,
        org_id: &str,
        app_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<Value> {
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/achievements",
                org_id,
                app_id
            ),
            body,
        )
        .await
    }

    /// Update an achievement.
    pub async fn update_achievement(
        &self,
        org_id: &str,
        app_id: &str,
        achievement_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<Value> {
        self.patch(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/achievements/{achievement_id}",
                org_id,
                app_id,
                achievement_id
            ),
            body,
        )
        .await
    }

    /// Delete an achievement.
    pub async fn delete_achievement(
        &self,
        org_id: &str,
        app_id: &str,
        achievement_id: &str,
    ) -> Result<()> {
        self.delete(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/achievements/{achievement_id}",
            org_id,
            app_id,
            achievement_id
        ))
        .await
    }
}
