//! Content types (copepod reference.md §7) and the content credential rule (§2).

use copepod_sdk::{CopepodClient, CopepodError};
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

const C: &str = "/api/platform/orgs/o1/apps/a1/content";

fn types_body() -> serde_json::Value {
    json!({ "items": [ { "name": "blog", "label": "Blog posts", "kind": "collection",
                          "public": true, "managed_by": "code", "entry_count": 8 } ] })
}

/// Answers 400 when a request carries both a bearer token and an API key.
struct OneCredential(serde_json::Value);
impl Respond for OneCredential {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        if req.headers.contains_key("authorization") && req.headers.contains_key("x-api-key") {
            return ResponseTemplate::new(400)
                .set_body_json(json!({ "code": "leaked", "message": "both credentials sent" }));
        }
        ResponseTemplate::new(200).set_body_json(self.0.clone())
    }
}

#[tokio::test]
async fn content_calls_send_the_session_and_never_the_key_too() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/types")))
        .and(header("authorization", "Bearer admin-token"))
        .respond_with(OneCredential(types_body()))
        .expect(1)
        .mount(&server)
        .await;
    let client = CopepodClient::builder()
        .base_url(server.uri())
        .token("admin-token")
        .api_key("site-key")
        .auto_refresh(false)
        .build()
        .unwrap();

    let list = client.list_content_types("o1", "a1").await.unwrap();

    assert_eq!(list.items[0].name, "blog");
    assert_eq!(list.items[0].entry_count, 8);
}

#[tokio::test]
async fn content_calls_use_the_key_when_nobody_is_signed_in() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/types")))
        .and(header("x-api-key", "site-key"))
        .respond_with(OneCredential(types_body()))
        .expect(1)
        .mount(&server)
        .await;
    let client = CopepodClient::builder()
        .base_url(server.uri())
        .api_key("site-key")
        .auto_refresh(false)
        .build()
        .unwrap();

    let list = client.app("o1", "a1").content().list_types().await.unwrap();

    assert_eq!(list.items[0].label, "Blog posts");
}

#[tokio::test]
async fn content_calls_without_any_credential_fail_before_sending() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(types_body()))
        .expect(0)
        .mount(&server)
        .await;
    let client = CopepodClient::builder()
        .base_url(server.uri())
        .auto_refresh(false)
        .build()
        .unwrap();

    let err = client.list_content_types("o1", "a1").await.unwrap_err();

    assert!(matches!(err, CopepodError::Auth(_)), "{err:?}");
}

#[tokio::test]
async fn a_hostile_app_id_is_refused_before_sending() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(types_body()))
        .expect(0)
        .mount(&server)
        .await;
    let client = CopepodClient::builder()
        .base_url(server.uri())
        .api_key("site-key")
        .auto_refresh(false)
        .build()
        .unwrap();

    let err = client.list_content_types("o1", "../x").await.unwrap_err();

    assert!(matches!(err, CopepodError::InvalidArgument(_)), "{err:?}");
}

/// Answers 400 when a request carries a bearer token.
struct NoBearer(serde_json::Value);
impl Respond for NoBearer {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        if req.headers.contains_key("authorization") {
            return ResponseTemplate::new(400)
                .set_body_json(json!({ "code": "leaked", "message": "app-user token sent" }));
        }
        ResponseTemplate::new(200).set_body_json(self.0.clone())
    }
}

async fn signed_in_app_user(server: &MockServer, api_key: Option<&str>) -> CopepodClient {
    Mock::given(method("POST"))
        .and(path(
            "/api/platform/orgs/o1/apps/a1/auth/users/auth-with-password",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "token": "app-user-token", "refresh_token": "app-refresh", "user": {
                "id": "u1", "email": "a@fixture.copepod.test",
                "created": "2026-12-01T00:00:00Z", "updated": "2026-12-01T00:00:00Z" } }),
        ))
        .mount(server)
        .await;
    let mut builder = CopepodClient::builder()
        .base_url(server.uri())
        .auto_refresh(false);
    if let Some(key) = api_key {
        builder = builder.api_key(key);
    }
    let client = builder.build().unwrap();
    client
        .app_login(
            "o1",
            "a1",
            "users",
            "a@fixture.copepod.test",
            "test-password",
        )
        .await
        .unwrap();
    client
}

#[tokio::test]
async fn an_app_user_session_is_never_sent_on_content_calls() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/types")))
        .and(header("x-api-key", "site-key"))
        .respond_with(NoBearer(types_body()))
        .expect(1)
        .mount(&server)
        .await;
    let client = signed_in_app_user(&server, Some("site-key")).await;

    client.list_content_types("o1", "a1").await.unwrap();
}

#[tokio::test]
async fn an_app_user_without_a_key_cannot_call_admin_content_routes() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/types")))
        .respond_with(ResponseTemplate::new(200).set_body_json(types_body()))
        .expect(0)
        .mount(&server)
        .await;
    let client = signed_in_app_user(&server, None).await;

    let err = client.list_content_types("o1", "a1").await.unwrap_err();

    assert!(matches!(err, CopepodError::Auth(_)), "{err:?}");
}
