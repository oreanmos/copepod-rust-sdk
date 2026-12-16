use std::sync::Arc;

use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use reqwest::{Method, RequestBuilder, StatusCode};
use serde::de::DeserializeOwned;
use serde::Serialize;
use url::Url;

use crate::auth::{TokenPair, TokenStore};
use crate::error::{CopepodError, Result};

#[derive(Clone)]
pub(crate) struct ApiKey(HeaderValue);

impl ApiKey {
    fn new(value: String) -> Result<Self> {
        if value.is_empty() || value.trim() != value {
            return Err(CopepodError::InvalidArgument(
                "API key cannot be empty or contain surrounding whitespace".into(),
            ));
        }

        let mut header = HeaderValue::from_bytes(value.as_bytes()).map_err(|_| {
            CopepodError::InvalidArgument("API key is not a valid HTTP header value".into())
        })?;
        header.set_sensitive(true);
        Ok(Self(header))
    }
}

impl std::fmt::Debug for ApiKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("<redacted>")
    }
}

/// The main client for interacting with the Copepod API.
#[derive(Debug, Clone)]
pub struct CopepodClient {
    pub(crate) http: reqwest::Client,
    pub(crate) base_url: Url,
    pub(crate) token_store: Arc<TokenStore>,
    pub(crate) auto_refresh: bool,
    pub(crate) api_key: Option<ApiKey>,
}

/// Builder for constructing a [`CopepodClient`].
pub struct CopepodClientBuilder {
    base_url: Option<String>,
    token: Option<String>,
    refresh_token: Option<String>,
    api_key: Option<String>,
    auto_refresh: bool,
    http_client: Option<reqwest::Client>,
}

impl CopepodClientBuilder {
    pub fn new() -> Self {
        Self {
            base_url: None,
            token: None,
            refresh_token: None,
            api_key: None,
            auto_refresh: true,
            http_client: None,
        }
    }

    /// Set the base URL of the Copepod server.
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = Some(url.into());
        self
    }

    /// Set an existing access token.
    pub fn token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    /// Set an existing refresh token.
    pub fn refresh_token(mut self, token: impl Into<String>) -> Self {
        self.refresh_token = Some(token.into());
        self
    }

    /// Set an application API key.
    ///
    /// API-key-only operations, such as transactional email delivery, send
    /// this value in `X-API-Key`. They do not send a Bearer token, even when
    /// the client is also configured with [`Self::token`]. The key is validated
    /// and marked sensitive when [`Self::build`] constructs the client.
    pub fn api_key(mut self, api_key: impl Into<String>) -> Self {
        self.api_key = Some(api_key.into());
        self
    }

    /// Enable or disable automatic token refresh (default: true).
    pub fn auto_refresh(mut self, enabled: bool) -> Self {
        self.auto_refresh = enabled;
        self
    }

    /// Provide a pre-configured `reqwest::Client` for connection pooling.
    /// The default client refuses cross-origin redirects; a custom one must
    /// set its own redirect policy so credentials never leave the origin.
    /// When set, the builder skips creating its own HTTP client.
    ///
    /// The default client negotiates gzip (`Accept-Encoding: gzip`) and decodes
    /// responses transparently; a custom client must enable reqwest's `gzip`
    /// option itself to keep that behaviour.
    pub fn http_client(mut self, client: reqwest::Client) -> Self {
        self.http_client = Some(client);
        self
    }

    /// Build the client.
    pub fn build(self) -> Result<CopepodClient> {
        let base_url_str = self
            .base_url
            .ok_or_else(|| CopepodError::Auth("base_url is required".into()))?;

        let mut base_url = Url::parse(&base_url_str)?;
        // Ensure trailing slash for proper path joining
        if !base_url.path().ends_with('/') {
            base_url.set_path(&format!("{}/", base_url.path()));
        }

        let token_store = if let Some(token) = self.token {
            Arc::new(TokenStore::with_token(TokenPair {
                token,
                refresh_token: self.refresh_token.unwrap_or_default(),
                expires_at: None,
            }))
        } else {
            Arc::new(TokenStore::new())
        };

        let http = if let Some(client) = self.http_client {
            client
        } else {
            reqwest::Client::builder()
                // X-API-Key and Authorization must never follow a redirect to
                // another origin; same-origin redirects continue.
                .redirect(reqwest::redirect::Policy::custom(|attempt| {
                    let same_origin = attempt.previous().last().is_some_and(|prev| {
                        prev.scheme() == attempt.url().scheme()
                            && prev.host_str() == attempt.url().host_str()
                            && prev.port_or_known_default() == attempt.url().port_or_known_default()
                    });
                    if attempt.previous().len() >= 10 || !same_origin {
                        attempt.stop()
                    } else {
                        attempt.follow()
                    }
                }))
                .default_headers({
                    let mut headers = HeaderMap::new();
                    headers.insert("Accept", HeaderValue::from_static("application/json"));
                    headers
                })
                .build()
                .map_err(CopepodError::from)?
        };

        Ok(CopepodClient {
            http,
            base_url,
            token_store,
            auto_refresh: self.auto_refresh,
            api_key: self.api_key.map(ApiKey::new).transpose()?,
        })
    }
}

impl Default for CopepodClientBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl CopepodClient {
    /// Create a new builder.
    pub fn builder() -> CopepodClientBuilder {
        CopepodClientBuilder::new()
    }

    /// Bind an organization ID and return a scoped helper.
    pub fn org<'a>(&'a self, org_id: impl Into<String>) -> crate::scoped::ScopedOrgClient<'a> {
        crate::scoped::ScopedOrgClient::new(self, org_id)
    }

    /// Bind an organization ID and app ID and return an app-scoped helper.
    pub fn app<'a>(
        &'a self,
        org_id: impl Into<String>,
        app_id: impl Into<String>,
    ) -> crate::scoped::ScopedAppClient<'a> {
        crate::scoped::ScopedAppClient::new(self, org_id, app_id)
    }

    /// Get a reference to the token store.
    pub fn token_store(&self) -> &Arc<TokenStore> {
        &self.token_store
    }

    /// Build a request with the given method and path (relative to base_url).
    pub(crate) fn request(&self, method: Method, path: &str) -> RequestBuilder {
        let url = self.base_url.join(path).unwrap_or_else(|_| {
            let mut u = self.base_url.clone();
            u.set_path(path);
            u
        });
        self.http.request(method, url)
    }

    /// Ensure we have a valid auth token, refreshing if needed.
    pub(crate) async fn ensure_auth(&self) -> Result<()> {
        if self.auto_refresh && self.token_store.needs_refresh().await {
            let pair = self
                .token_store
                .get()
                .await
                .ok_or_else(|| CopepodError::Auth("No token available for refresh".into()))?;

            if pair.refresh_token.is_empty() {
                return Err(CopepodError::Auth("No refresh token available".into()));
            }

            // Call the refresh endpoint
            let url = self.base_url.join("api/platform/auth/refresh")?;
            let resp = self
                .http
                .post(url)
                .json(&serde_json::json!({ "refresh_token": pair.refresh_token }))
                .send()
                .await?;

            if !resp.status().is_success() {
                let status = resp.status().as_u16();
                let body: serde_json::Value = resp.json().await.unwrap_or_default();
                return Err(CopepodError::Api {
                    status,
                    code: body.get("code").and_then(|v| v.as_str()).map(String::from),
                    message: body
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Token refresh failed")
                        .to_string(),
                });
            }

            let auth_resp: crate::models::AuthResponse = resp.json().await?;
            self.token_store
                .set(TokenPair {
                    token: auth_resp.token.clone(),
                    refresh_token: auth_resp.refresh_token.clone(),
                    expires_at: None,
                })
                .await;
        }
        Ok(())
    }

    /// Add authorization header to a request builder.
    pub(crate) async fn auth_request(&self, method: Method, path: &str) -> Result<RequestBuilder> {
        self.ensure_auth().await?;
        let mut builder = self.request(method, path);
        if let Some(pair) = self.token_store.get().await {
            builder = builder.header(AUTHORIZATION, format!("Bearer {}", pair.token));
        }
        Ok(builder)
    }

    /// Build a request authenticated only with the configured application API key.
    pub(crate) fn api_key_request(&self, method: Method, path: &str) -> Result<RequestBuilder> {
        let api_key = self.api_key.as_ref().ok_or_else(|| {
            CopepodError::Auth("An API key is required for this operation".into())
        })?;

        Ok(self
            .request(method, path)
            .header("X-API-Key", api_key.0.clone()))
    }

    /// Perform an authenticated GET request and deserialize the response.
    pub(crate) async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let resp = self.auth_request(Method::GET, path).await?.send().await?;
        Self::handle_response(resp).await
    }

    /// Perform an unauthenticated GET request and deserialize the response.
    pub(crate) async fn get_public<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let resp = self.request(Method::GET, path).send().await?;
        Self::handle_response(resp).await
    }

    /// Perform an unauthenticated GET request with query parameters and
    /// deserialize the response.
    pub(crate) async fn get_public_with_query<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T> {
        let resp = self.request(Method::GET, path).query(query).send().await?;
        Self::handle_response(resp).await
    }

    /// Perform an authenticated POST request with a JSON body.
    pub(crate) async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Result<T> {
        let resp = self
            .auth_request(Method::POST, path)
            .await?
            .json(body)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    /// Perform an unauthenticated POST request with a JSON body.
    pub(crate) async fn post_public<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Result<T> {
        let resp = self.request(Method::POST, path).json(body).send().await?;
        Self::handle_response(resp).await
    }

    /// Perform an authenticated POST request with no response body.
    pub(crate) async fn post_empty(&self, path: &str, body: &impl Serialize) -> Result<()> {
        let resp = self
            .auth_request(Method::POST, path)
            .await?
            .json(body)
            .send()
            .await?;
        Self::handle_empty_response(resp).await
    }

    /// Perform an authenticated POST request, returning raw JSON Value.
    pub(crate) async fn post_raw(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Result<serde_json::Value> {
        let resp = self
            .auth_request(Method::POST, path)
            .await?
            .json(body)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    /// Perform an authenticated PATCH request with a JSON body.
    pub(crate) async fn patch<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Result<T> {
        let resp = self
            .auth_request(Method::PATCH, path)
            .await?
            .json(body)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    /// Perform an authenticated PUT request with a JSON body.
    pub(crate) async fn put<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Result<T> {
        let resp = self
            .auth_request(Method::PUT, path)
            .await?
            .json(body)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    /// Perform an authenticated PUT request with no response body.
    #[allow(dead_code)]
    pub(crate) async fn put_empty(&self, path: &str, body: &impl Serialize) -> Result<()> {
        let resp = self
            .auth_request(Method::PUT, path)
            .await?
            .json(body)
            .send()
            .await?;
        Self::handle_empty_response(resp).await
    }

    /// Perform an authenticated DELETE request.
    pub(crate) async fn delete(&self, path: &str) -> Result<()> {
        let resp = self
            .auth_request(Method::DELETE, path)
            .await?
            .send()
            .await?;
        Self::handle_empty_response(resp).await
    }

    /// Perform an authenticated DELETE request with a JSON body.
    pub(crate) async fn delete_with_body<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Result<T> {
        let resp = self
            .auth_request(Method::DELETE, path)
            .await?
            .json(body)
            .send()
            .await?;
        Self::handle_response(resp).await
    }

    /// Handle a JSON response, mapping errors. (crate-public for use by query builder, etc.)
    pub(crate) async fn handle_response_pub<T: DeserializeOwned>(
        resp: reqwest::Response,
    ) -> Result<T> {
        Self::handle_response(resp).await
    }

    /// Map a non-success response to its [`CopepodError`] (same mapping as every JSON call).
    pub(crate) async fn error_from_response(resp: reqwest::Response) -> CopepodError {
        let status = resp.status();
        match Self::map_error::<()>(status, resp).await {
            Err(error) => error,
            Ok(()) => unreachable!("map_error always returns Err"),
        }
    }

    /// Handle a JSON response, mapping errors.
    async fn handle_response<T: DeserializeOwned>(resp: reqwest::Response) -> Result<T> {
        let status = resp.status();
        if status.is_success() {
            let body = resp.json::<T>().await?;
            Ok(body)
        } else {
            Self::map_error(status, resp).await
        }
    }

    /// Handle a response that should have no body.
    pub(crate) async fn handle_empty_response(resp: reqwest::Response) -> Result<()> {
        let status = resp.status();
        if status.is_success() {
            Ok(())
        } else {
            Self::map_error(status, resp).await
        }
    }

    /// Map an error response to CopepodError::Api.
    ///
    /// Tries to parse the body as a Copepod-shaped JSON error
    /// (`{"code": "...", "message": "..."}`). If that fails (e.g. an upstream
    /// proxy returned a plain-text error like
    /// `"failed to reach primary node"`), falls back to the raw body text so
    /// the real reason isn't lost. The fallback message is truncated to
    /// [`MAX_ERROR_BODY_CHARS`] characters to bound log size.
    async fn map_error<T>(status: StatusCode, resp: reqwest::Response) -> Result<T> {
        let bytes = resp.bytes().await.unwrap_or_default();
        if let Some(error) = crate::error_decode::typed_error(status.as_u16(), &bytes) {
            return Err(error);
        }
        let (code, message) = decode_error_body(&bytes);
        // Only the rollout capacity, checkout_pending, revision_conflict,
        // credits_exhausted and content-management errors get the dedicated variant; every
        // other error keeps the `Api` shape consumers already match on.
        let body = serde_json::from_slice::<serde_json::Value>(&bytes).ok();
        let details = match code.as_deref() {
            Some(
                crate::error::ROLLOUT_NEEDS_OUTAGE_CODE | crate::error::ROLLOUT_NEEDS_CAPACITY_CODE,
            ) => body
                .and_then(|value| value.get("details").cloned())
                .filter(|details| !details.is_null()),
            // The server puts `checkout_url` and `expires_at` at the top level.
            Some(crate::error::CHECKOUT_PENDING_CODE) => body.filter(|value| value.is_object()),
            // `current_rev`, `remaining_total`, `resets_at`, the pause's `scope` and `until` and a
            // `product_invalid`'s `field` and an
            // `identity_conflict`'s `rows` also sit at the top level.
            Some(
                crate::error::REVISION_CONFLICT_CODE
                | crate::error::CREDITS_EXHAUSTED_CODE
                | crate::error::AI_CREDITS_EXHAUSTED_CODE
                | crate::error::AI_REQUEST_REPLAYED_CODE
                | crate::error::AI_PAUSED_FOR_REVIEW_CODE
                | crate::error::ACCOUNT_SUSPENDED_CODE
                | crate::error::PRODUCT_INVALID_CODE
                | crate::error::IDENTITY_CONFLICT_CODE,
            ) => body.filter(|value| value.is_object()),
            Some(code) if crate::error::CONTENT_DETAIL_CODES.contains(&code) => body
                .and_then(|value| value.get("details").cloned())
                .filter(|details| !details.is_null()),
            _ => None,
        };
        Err(match details {
            Some(details) => CopepodError::ApiWithDetails {
                status: status.as_u16(),
                code,
                message,
                details,
            },
            None => CopepodError::Api {
                status: status.as_u16(),
                code,
                message,
            },
        })
    }
}

/// Maximum number of characters we keep when falling back to a plain-text
/// error body. Long upstream HTML/text bodies are truncated to bound log
/// size while still carrying enough context to debug.
const MAX_ERROR_BODY_CHARS: usize = 512;

/// Decode a Copepod error response body into `(code, message)`.
///
/// 1. Try to parse as JSON `{"code": ..., "message": ...}`.
/// 2. Otherwise, fall back to the UTF-8 body text (trimmed and truncated).
/// 3. If the body is empty, fall back to `"Unknown error"`.
pub(crate) fn decode_error_body(bytes: &[u8]) -> (Option<String>, String) {
    if let Ok(value) = serde_json::from_slice::<serde_json::Value>(bytes) {
        let code = value.get("code").and_then(|v| v.as_str()).map(String::from);
        if let Some(msg) = value.get("message").and_then(|v| v.as_str()) {
            return (code, msg.to_string());
        }
        // JSON parsed but didn't have a `message`; surface the JSON itself.
        if !value.is_null() {
            return (
                code,
                truncate_chars(&value.to_string(), MAX_ERROR_BODY_CHARS),
            );
        }
    }

    let text = std::str::from_utf8(bytes).unwrap_or("").trim();
    if text.is_empty() {
        return (None, "Unknown error".to_string());
    }
    (None, truncate_chars(text, MAX_ERROR_BODY_CHARS))
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let truncated: String = s.chars().take(max_chars).collect();
    format!("{truncated}…")
}

#[cfg(test)]
mod error_body_tests {
    use super::{decode_error_body, truncate_chars};

    #[test]
    fn decodes_copepod_json_error_shape() {
        let body =
            br#"{"code":"refresh_family_not_found","message":"refresh token family not found"}"#;
        let (code, msg) = decode_error_body(body);
        assert_eq!(code.as_deref(), Some("refresh_family_not_found"));
        assert_eq!(msg, "refresh token family not found");
    }

    #[test]
    fn falls_back_to_plain_text_body() {
        let body = b"failed to reach primary node";
        let (code, msg) = decode_error_body(body);
        assert!(code.is_none());
        assert_eq!(msg, "failed to reach primary node");
    }

    #[test]
    fn empty_body_yields_unknown_error() {
        let (code, msg) = decode_error_body(b"");
        assert!(code.is_none());
        assert_eq!(msg, "Unknown error");
    }

    #[test]
    fn json_without_message_field_is_preserved() {
        let body = br#"{"detail":"something else"}"#;
        let (code, msg) = decode_error_body(body);
        assert!(code.is_none());
        assert!(msg.contains("detail"));
    }

    #[test]
    fn long_text_body_is_truncated() {
        let long = "x".repeat(2000);
        let (_code, msg) = decode_error_body(long.as_bytes());
        assert!(msg.chars().count() <= 513); // 512 + ellipsis
        assert!(msg.ends_with('…'));
    }

    #[test]
    fn truncate_chars_handles_multi_byte() {
        let s = "ééééé";
        assert_eq!(truncate_chars(s, 3), "ééé…");
        assert_eq!(truncate_chars(s, 10), "ééééé");
    }
}
