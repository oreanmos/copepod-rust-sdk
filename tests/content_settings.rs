//! Website settings of content management (copepod reference.md §7 "Preview and settings").

use copepod_sdk::{ContentSettingsUpdate, CopepodClient, CopepodError};
use serde_json::{json, Value};
use wiremock::matchers::{any, body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const C: &str = "/api/platform/orgs/o1/apps/a1/content";

fn client(server: &MockServer, token: Option<&str>) -> CopepodClient {
    let mut builder = CopepodClient::builder()
        .base_url(server.uri())
        .api_key("cms-key")
        .auto_refresh(false);
    if let Some(token) = token {
        builder = builder.token(token);
    }
    builder.build().unwrap()
}

fn settings(secret: Value) -> Value {
    json!({ "site_url": "https://www.example.com", "preview_path": "/api/preview",
            "webhook_path": "/api/content-changed", "keep_versions": 50,
            "webhook_secret": secret, "webhook_id": "wh_1" })
}

fn update() -> ContentSettingsUpdate {
    ContentSettingsUpdate {
        site_url: "https://www.example.com".into(),
        preview_path: "/api/preview".into(),
        webhook_path: "/api/content-changed".into(),
        keep_versions: 50,
    }
}

#[tokio::test]
async fn get_settings_reads_them() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/settings")))
        .and(header("x-api-key", "cms-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(settings(Value::Null)))
        .expect(2)
        .mount(&server)
        .await;
    let client = client(&server, None);

    let found = client.get_content_settings("o1", "a1").await.unwrap();
    let scoped = client.app("o1", "a1").content().settings().await.unwrap();

    assert_eq!(found, scoped);
    assert_eq!(found.keep_versions, 50);
    assert_eq!(found.webhook_id.as_deref(), Some("wh_1"));
    assert!(found.webhook_secret.is_none());
}

#[tokio::test]
async fn put_settings_sends_them_and_reads_the_secret_without_printing_it() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path(format!("{C}/settings")))
        .and(body_json(json!({
            "site_url": "https://www.example.com", "preview_path": "/api/preview",
            "webhook_path": "/api/content-changed", "keep_versions": 50 })))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(settings(json!("test-webhook-secret"))),
        )
        .expect(2)
        .mount(&server)
        .await;
    let client = client(&server, None);

    let saved = client
        .put_content_settings("o1", "a1", &update())
        .await
        .unwrap();
    client
        .app("o1", "a1")
        .content()
        .put_settings(&update())
        .await
        .unwrap();

    assert_eq!(saved.webhook_secret.as_deref(), Some("test-webhook-secret"));
    let printed = format!("{saved:?}");
    assert!(printed.contains("<redacted>"), "{printed}");
    assert!(!printed.contains("test-webhook-secret"), "{printed}");
}

#[tokio::test]
async fn test_webhook_reads_the_result_with_and_without_a_status() {
    let server = MockServer::start().await;
    let at = format!("{C}/settings/test-webhook");
    Mock::given(method("POST"))
        .and(path(at.clone()))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "delivered": true, "status": 200, "message": "The website answered 200." }),
        ))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(at))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(
                json!({ "delivered": false, "status": null, "message": "No answer." }),
            ),
        )
        .mount(&server)
        .await;
    let client = client(&server, None);

    let answered = client.test_content_webhook("o1", "a1").await.unwrap();
    let silent = client
        .app("o1", "a1")
        .content()
        .test_webhook()
        .await
        .unwrap();

    assert_eq!((answered.delivered, answered.status), (true, Some(200)));
    assert_eq!((silent.delivered, silent.status), (false, None));
}

#[tokio::test]
async fn a_bad_setting_names_its_field() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "code": "content_bad_settings", "message": "m", "details": { "field": "site_url" } })))
        .mount(&server)
        .await;

    let err = client(&server, None)
        .put_content_settings("o1", "a1", &update())
        .await
        .unwrap_err();

    assert!(err.is_content_bad_settings());
    assert_eq!(err.api_details().unwrap()["field"], "site_url");
}

#[tokio::test]
async fn a_session_client_sends_the_bearer_and_no_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/settings")))
        .and(header("authorization", "Bearer admin-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(settings(Value::Null)))
        .expect(1)
        .mount(&server)
        .await;

    client(&server, Some("admin-token"))
        .get_content_settings("o1", "a1")
        .await
        .unwrap();

    let requests = server.received_requests().await.unwrap();
    assert!(!requests[0].headers.contains_key("x-api-key"));
}

#[tokio::test]
async fn invalid_ids_are_refused_before_sending() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;
    let c = client(&server, None);

    let errors = [
        c.get_content_settings("a/b", "a1").await.unwrap_err(),
        c.put_content_settings("o1", "a/b", &update())
            .await
            .unwrap_err(),
        c.test_content_webhook("o1", "a/b").await.unwrap_err(),
    ];

    for err in errors {
        assert!(matches!(err, CopepodError::InvalidArgument(_)), "{err:?}");
    }
}
