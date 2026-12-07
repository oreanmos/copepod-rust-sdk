use crate::api::path::route;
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
        let url = route!(
            "api/platform/auth/oauth/{provider}/callback?code={code}&state={state}",
            provider
        );
        self.get(&url).await
    }
}
