use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::CdnRule;

/// The answer around an app's CDN rules.
#[derive(serde::Deserialize)]
struct CdnAnswer {
    cdn: Option<CdnRule>,
}

impl CopepodClient {
    /// Get CDN rules for an app; `None` until the first [`Self::update_cdn_rules`].
    pub async fn get_cdn_rules(&self, app_id: &str) -> Result<Option<CdnRule>> {
        let answer: CdnAnswer = self
            .get(&route!("api/platform/apps/{app_id}/cdn", app_id))
            .await?;
        Ok(answer.cdn)
    }

    /// Update CDN rules for an app.
    pub async fn update_cdn_rules(
        &self,
        app_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<CdnRule> {
        self.patch(&route!("api/platform/apps/{app_id}/cdn", app_id), body)
            .await
    }

    /// Purge CDN cache for an app.
    pub async fn purge_cdn(&self, app_id: &str) -> Result<serde_json::Value> {
        self.post(
            &route!("api/platform/apps/{app_id}/cdn/purge", app_id),
            &serde_json::json!({}),
        )
        .await
    }
}
