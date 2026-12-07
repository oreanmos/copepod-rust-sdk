use crate::api::path::{route, with_query};
use crate::client::CopepodClient;
use crate::error::Result;

impl CopepodClient {
    /// Get the OAuth authorization URL for a provider.
    pub async fn get_oauth_authorize_url(&self, provider: &str) -> Result<serde_json::Value> {
        self.get(&route!(
            "api/platform/auth/oauth/{provider}/authorize",
            provider
        ))
        .await
    }

    /// Handle OAuth callback (exchange code for tokens).
    pub async fn oauth_callback(
        &self,
        provider: &str,
        code: &str,
        state: &str,
    ) -> Result<crate::models::AuthResponse> {
        let url = with_query(
            route!("api/platform/auth/oauth/{provider}/callback", provider),
            &[("code", code), ("state", state)],
        );
        self.get(&url).await
    }
}
