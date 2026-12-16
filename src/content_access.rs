//! The credential rule of the content routes (copepod reference.md §2): the session's bearer
//! token when one is stored, otherwise the API key, never both. An app user's session is never
//! sent: app users are visitors to content.

use reqwest::{Method, RequestBuilder};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};

impl CopepodClient {
    /// Whether a session other than an app user's is stored.
    pub(crate) async fn has_dashboard_session(&self) -> bool {
        self.token_store.get().await.is_some() && !self.token_store.is_app_session()
    }

    /// Admin content routes. Neither credential: `CopepodError::Auth`, nothing sent.
    pub(crate) async fn content_request(
        &self,
        method: Method,
        path: &str,
    ) -> Result<RequestBuilder> {
        if self.has_dashboard_session().await {
            return self.auth_request(method, path).await;
        }
        if self.api_key.is_some() {
            return self.api_key_request(method, path);
        }
        Err(CopepodError::Auth(
            "sign in or set an API key to manage content".into(),
        ))
    }

    /// Delivery routes: the same, but with neither credential the request goes out bare.
    #[allow(dead_code)] // first used by the delivery routes
    pub(crate) async fn delivery_request(
        &self,
        method: Method,
        path: &str,
    ) -> Result<RequestBuilder> {
        if self.has_dashboard_session().await {
            return self.auth_request(method, path).await;
        }
        if self.api_key.is_some() {
            return self.api_key_request(method, path);
        }
        Ok(self.request(method, path))
    }

    /// Send a content request with an optional JSON body and decode the answer.
    pub(crate) async fn content_json<T: DeserializeOwned, B: Serialize + ?Sized>(
        &self,
        method: Method,
        path: &str,
        body: Option<&B>,
    ) -> Result<T> {
        let mut request = self.content_request(method, path).await?;
        if let Some(body) = body {
            request = request.json(body);
        }
        CopepodClient::handle_response_pub(request.send().await?).await
    }
}
