//! Content types (copepod reference.md §7) and the content credential rule (§2).

use copepod_sdk::{
    ContentManagedBy, ContentTypeInput, ContentTypeKind, CopepodClient, CopepodError,
};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path, query_param, query_param_is_missing};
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

fn key_client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .api_key("cms-key")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn session_client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("admin-token")
        .api_key("cms-key")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn type_body(managed_by: &str) -> serde_json::Value {
    json!({ "label": "Blog posts", "singular": "Blog post", "kind": "collection",
            "path": "/blog/{slug}", "public": true, "review": false, "title_field": "title",
            "managed_by": managed_by,
            "fields": [ { "name": "title", "kind": "text", "required": true },
                        { "name": "slug", "kind": "slug", "from": "title" } ],
            "name": "blog", "collection_id": "col_1", "entry_count": 8,
            "updated": "2026-12-14T16:20:00Z" })
}

fn type_input() -> ContentTypeInput {
    ContentTypeInput {
        label: "Blog posts".into(),
        singular: None,
        kind: ContentTypeKind::Collection,
        path: Some("/blog/{slug}".into()),
        public: true,
        review: false,
        title_field: None,
        managed_by: ContentManagedBy::Code,
        fields: vec![json!({ "name": "title", "kind": "text" })],
        allow_destructive: None,
        adopt: None,
    }
}

fn input_wire() -> serde_json::Value {
    json!({ "label": "Blog posts", "kind": "collection", "path": "/blog/{slug}",
            "public": true, "review": false, "managed_by": "code",
            "fields": [ { "name": "title", "kind": "text" } ] })
}

#[tokio::test]
async fn get_content_type_reads_the_definition() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/types/blog")))
        .and(header("x-api-key", "cms-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(type_body("code")))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);

    let info = client.get_content_type("o1", "a1", "blog").await.unwrap();

    assert_eq!(info.name, "blog");
    assert_eq!(info.singular.as_deref(), Some("Blog post"));
    assert_eq!(info.managed_by, ContentManagedBy::Code);
    assert_eq!(info.fields[1]["from"], "title");
    assert_eq!(info.collection_id.as_deref(), Some("col_1"));
    assert_eq!(info.entry_count, 8);
    let scoped = client.app("o1", "a1").content().get_type("blog").await;
    assert_eq!(scoped.unwrap(), info);
}

#[tokio::test]
async fn put_content_type_dry_run_sends_the_query_and_reads_the_changes() {
    let server = MockServer::start().await;
    let mut dry = type_body("code");
    for key in ["collection_id", "entry_count", "updated"] {
        dry.as_object_mut().unwrap().remove(key);
    }
    Mock::given(method("PUT"))
        .and(path(format!("{C}/types/blog")))
        .and(query_param("dry_run", "true"))
        .and(body_json(input_wire()))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "type": dry, "destructive": false, "applied": false,
            "changes": [ { "kind": "add_field", "field": "title", "detail": "Adds Title." } ] })))
        .expect(1)
        .mount(&server)
        .await;

    let result = key_client(&server)
        .put_content_type("o1", "a1", "blog", &type_input(), true)
        .await
        .unwrap();

    assert!(!result.applied);
    assert_eq!(result.changes[0].kind, "add_field");
    assert_eq!(result.content_type.name, "blog");
    assert!(result.content_type.updated.is_none());
}

#[tokio::test]
async fn put_content_type_applies_without_a_query_and_sends_the_flags() {
    let server = MockServer::start().await;
    let mut wire = input_wire();
    wire["allow_destructive"] = json!(true);
    wire["adopt"] = json!(true);
    Mock::given(method("PUT"))
        .and(path(format!("{C}/types/blog")))
        .and(query_param_is_missing("dry_run"))
        .and(body_json(wire))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "type": type_body("code"), "destructive": true, "applied": true, "changes": [] })))
        .expect(1)
        .mount(&server)
        .await;
    let mut input = type_input();
    input.allow_destructive = Some(true);
    input.adopt = Some(true);

    let result = key_client(&server)
        .app("o1", "a1")
        .content()
        .put_type("blog", &input, false)
        .await
        .unwrap();

    assert!(result.applied && result.destructive);
}

#[tokio::test]
async fn manage_content_type_here_sends_only_the_session() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{C}/types/blog/manage-here")))
        .and(header("authorization", "Bearer admin-token"))
        .respond_with(OneCredential(type_body("admin")))
        .expect(2)
        .mount(&server)
        .await;
    let client = session_client(&server);

    let info = client
        .manage_content_type_here("o1", "a1", "blog")
        .await
        .unwrap();
    client
        .app("o1", "a1")
        .content()
        .manage_type_here("blog")
        .await
        .unwrap();

    assert_eq!(info.managed_by, ContentManagedBy::Admin);
}

#[tokio::test]
async fn manage_content_type_here_needs_a_dashboard_session() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{C}/types/blog/manage-here")))
        .respond_with(ResponseTemplate::new(200).set_body_json(type_body("admin")))
        .expect(0)
        .mount(&server)
        .await;

    let with_key = key_client(&server)
        .manage_content_type_here("o1", "a1", "blog")
        .await
        .unwrap_err();
    let app_user = signed_in_app_user(&server, Some("cms-key"))
        .await
        .manage_content_type_here("o1", "a1", "blog")
        .await
        .unwrap_err();

    assert!(matches!(with_key, CopepodError::Auth(_)), "{with_key:?}");
    assert!(matches!(app_user, CopepodError::Auth(_)), "{app_user:?}");
}

#[tokio::test]
async fn delete_content_type_accepts_204_and_reports_in_use() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path(format!("{C}/types/blog")))
        .and(header("x-api-key", "cms-key"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path(format!("{C}/types/team")))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "code": "content_type_in_use", "message": "m", "details": { "entries": 8 } })))
        .mount(&server)
        .await;
    let client = key_client(&server);

    client
        .delete_content_type("o1", "a1", "blog")
        .await
        .unwrap();
    let err = client
        .app("o1", "a1")
        .content()
        .delete_type("team")
        .await
        .unwrap_err();

    assert!(err.is_content_type_in_use());
    assert_eq!(err.api_details().unwrap()["entries"], 8);
}

#[tokio::test]
async fn invalid_ids_are_refused_before_sending() {
    let server = MockServer::start().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;
    let c = session_client(&server);
    let long = "a".repeat(41);
    for bad in ["a/b", "", "Blog", "1blog", "_blog", "blog-posts", &long] {
        let mut errors = vec![
            c.get_content_type("o1", "a1", bad).await.unwrap_err(),
            c.put_content_type("o1", "a1", bad, &type_input(), false)
                .await
                .unwrap_err(),
            c.manage_content_type_here("o1", "a1", bad)
                .await
                .unwrap_err(),
            c.delete_content_type("o1", "a1", bad).await.unwrap_err(),
        ];
        errors.push(c.get_content_type("a/b", "a1", "blog").await.unwrap_err());
        errors.push(
            c.delete_content_type("o1", "a/b", "blog")
                .await
                .unwrap_err(),
        );
        for err in errors {
            assert!(
                matches!(err, CopepodError::InvalidArgument(_)),
                "{bad:?}: {err:?}"
            );
        }
    }
}
