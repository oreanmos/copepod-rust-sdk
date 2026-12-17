//! Content delivery and preview (copepod reference.md §2, §9).

use copepod_sdk::{ContentDeliveryOptions, ContentDeliveryQuery, CopepodClient, CopepodError};
use serde_json::{json, Value};
use wiremock::matchers::{any, body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

const C: &str = "/api/platform/orgs/o1/apps/a1/content";

struct NoCredentials(Value);
impl Respond for NoCredentials {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let leaked = ["authorization", "x-api-key", "x-content-preview"]
            .iter()
            .any(|h| req.headers.contains_key(*h));
        if leaked {
            return ResponseTemplate::new(400)
                .set_body_json(json!({ "code": "leaked", "message": "m" }));
        }
        ResponseTemplate::new(200).set_body_json(self.0.clone())
    }
}

fn post() -> Value {
    json!({ "id": "e1", "type": "blog", "slug": "keeping-every-write",
            "path": "/blog/keeping-every-write", "version": 3,
            "published_at": "2026-11-26T09:12:00Z", "updated_at": "2026-12-03T11:20:00Z",
            "data": { "title": "Keeping every write when a server dies",
                      "author": { "id": "e_carlo", "type": "team", "slug": "carlo",
                                  "path": "/team/carlo", "data": { "name": "Carlo" } } } })
}

fn visitor(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn key_client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .api_key("site-key")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

fn one_page(items: Value) -> Value {
    json!({ "items": items, "page": 1, "per_page": 20, "total_items": 1, "total_pages": 1 })
}

fn plain() -> ContentDeliveryOptions {
    ContentDeliveryOptions::default()
}

#[tokio::test]
async fn a_visitor_reads_a_public_entry_without_credentials() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/delivery/blog/keeping-every-write")))
        .and(query_param("expand", "author"))
        .respond_with(NoCredentials(post()))
        .expect(1)
        .mount(&server)
        .await;
    let options = ContentDeliveryOptions {
        expand: vec!["author".into()],
        ..Default::default()
    };

    let entry = visitor(&server)
        .get_delivery_entry("o1", "a1", "blog", "keeping-every-write", &options)
        .await
        .unwrap();

    assert_eq!(entry.version, 3);
    assert_eq!(entry.path.as_deref(), Some("/blog/keeping-every-write"));
    assert_eq!(entry.data["author"]["data"]["name"], "Carlo");
    assert!(!entry.preview);
}

#[tokio::test]
async fn a_visitor_reads_lists_singles_and_the_sitemap_bare() {
    let server = MockServer::start().await;
    let home = json!({ "id": "e2", "type": "home", "slug": null, "path": null, "version": 1,
                       "published_at": "2026-11-26T09:12:00Z",
                       "updated_at": "2026-11-26T09:12:00Z", "data": {} });
    let sitemap = json!({ "items": [
        { "type": "blog", "path": "/blog/x", "updated": "2026-12-03T11:20:00Z" } ] });
    for (suffix, body) in [
        ("/delivery/blog", one_page(json!([post()]))),
        ("/delivery/single/home", home),
        ("/delivery/sitemap", sitemap),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("{C}{suffix}")))
            .respond_with(NoCredentials(body))
            .expect(2)
            .mount(&server)
            .await;
    }
    let client = visitor(&server);
    let scoped = client.app("o1", "a1").content();
    let query = ContentDeliveryQuery::default();

    let list = client
        .list_delivery_entries("o1", "a1", "blog", &query)
        .await
        .unwrap();
    let single = client
        .get_delivery_single("o1", "a1", "home", &plain())
        .await
        .unwrap();
    let map = client.get_delivery_sitemap("o1", "a1").await.unwrap();
    scoped.delivery_list("blog", &query).await.unwrap();
    scoped.delivery_single("home", &plain()).await.unwrap();
    scoped.sitemap().await.unwrap();

    assert_eq!(list.items[0].slug.as_deref(), Some("keeping-every-write"));
    assert_eq!(list.total_items, 1);
    assert!(single.slug.is_none() && single.path.is_none());
    assert_eq!(map.items[0].type_name, "blog");
    assert_eq!(map.items[0].path, "/blog/x");
    let requests = server.received_requests().await.unwrap();
    assert!(requests.iter().all(|r| r.url.query().is_none()));
}

#[tokio::test]
async fn a_key_client_sends_only_the_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/delivery/blog/a")))
        .and(header("x-api-key", "site-key"))
        .respond_with(ok(post()))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);

    client
        .get_delivery_entry("o1", "a1", "blog", "a", &plain())
        .await
        .unwrap();
    client
        .app("o1", "a1")
        .content()
        .delivery_get("blog", "a", &plain())
        .await
        .unwrap();

    let requests = server.received_requests().await.unwrap();
    assert!(!requests[0].headers.contains_key("authorization"));
    assert!(!requests[0].headers.contains_key("x-content-preview"));
}

#[tokio::test]
async fn a_session_client_sends_only_the_bearer() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/delivery/sitemap")))
        .and(header("authorization", "Bearer admin-token"))
        .respond_with(ok(json!({ "items": [] })))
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

    client.get_delivery_sitemap("o1", "a1").await.unwrap();

    let requests = server.received_requests().await.unwrap();
    assert!(!requests[0].headers.contains_key("x-api-key"));
}

#[tokio::test]
async fn an_app_user_session_reads_delivery_bare() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ok(
            json!({ "token": "app-user-token", "refresh_token": "r", "user": {
            "id": "u1", "email": "a@fixture.copepod.test",
            "created": "2026-12-01T00:00:00Z", "updated": "2026-12-01T00:00:00Z" } }),
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/delivery/blog/a")))
        .respond_with(NoCredentials(post()))
        .expect(1)
        .mount(&server)
        .await;
    let client = visitor(&server);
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
        .get_delivery_entry("o1", "a1", "blog", "a", &plain())
        .await
        .unwrap();
}

#[tokio::test]
async fn the_preview_token_goes_in_its_own_header() {
    let server = MockServer::start().await;
    let mut draft = post();
    draft["preview"] = json!(true);
    for suffix in ["/delivery/blog/a", "/delivery/single/home"] {
        Mock::given(method("GET"))
            .and(path(format!("{C}{suffix}")))
            .and(header("x-content-preview", "tok.sig"))
            .and(header("x-api-key", "site-key"))
            .respond_with(ok(draft.clone()))
            .expect(1)
            .mount(&server)
            .await;
    }
    let client = key_client(&server);
    let options = ContentDeliveryOptions {
        preview_token: Some("tok.sig".into()),
        ..Default::default()
    };

    let entry = client
        .get_delivery_entry("o1", "a1", "blog", "a", &options)
        .await
        .unwrap();
    client
        .get_delivery_single("o1", "a1", "home", &options)
        .await
        .unwrap();

    assert!(entry.preview);
    let requests = server.received_requests().await.unwrap();
    assert!(requests.iter().all(|r| !r.url.as_str().contains("tok.sig")));
    let printed = format!("{options:?}");
    assert!(printed.contains("<redacted>"), "{printed}");
    assert!(!printed.contains("tok.sig"), "{printed}");
}

#[tokio::test]
async fn a_preview_token_that_is_not_a_header_value_is_refused_without_echoing_it() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ok(post()))
        .expect(0)
        .mount(&server)
        .await;
    let options = ContentDeliveryOptions {
        preview_token: Some("secret\nvalue".into()),
        ..Default::default()
    };

    let err = key_client(&server)
        .get_delivery_entry("o1", "a1", "blog", "a", &options)
        .await
        .unwrap_err();

    assert!(matches!(err, CopepodError::InvalidArgument(_)), "{err:?}");
    assert!(!format!("{err:?} {err}").contains("secret"));
}

#[tokio::test]
async fn a_refused_preview_token_is_coded() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(401).set_body_json(
            json!({ "code": "content_preview_invalid", "message": "This preview has expired." }),
        ))
        .mount(&server)
        .await;

    let err = key_client(&server)
        .get_delivery_single("o1", "a1", "home", &plain())
        .await
        .unwrap_err();

    assert!(err.is_content_preview_invalid(), "{err:?}");
}

#[tokio::test]
async fn list_sends_every_query_parameter() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/delivery/blog")))
        .and(query_param(
            "filter",
            "topics ~ \"Reliability\" && id != \"a&b\"",
        ))
        .and(query_param("sort", "-published_at,title"))
        .and(query_param("fields", "title,cover"))
        .and(query_param("expand", "author,team"))
        .and(query_param("q", "server"))
        .and(query_param("page", "2"))
        .and(query_param("per_page", "100"))
        .respond_with(NoCredentials(one_page(json!([]))))
        .expect(1)
        .mount(&server)
        .await;
    let query = ContentDeliveryQuery {
        filter: Some("topics ~ \"Reliability\" && id != \"a&b\"".into()),
        sort: Some("-published_at,title".into()),
        q: Some("server".into()),
        fields: vec!["title".into(), "cover".into()],
        expand: vec!["author".into(), "team".into()],
        page: Some(2),
        per_page: Some(100),
    };

    visitor(&server)
        .list_delivery_entries("o1", "a1", "blog", &query)
        .await
        .unwrap();
}

#[tokio::test]
async fn bad_arguments_are_refused_before_sending() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ok(post()))
        .expect(0)
        .mount(&server)
        .await;
    let c = key_client(&server);
    let over = ContentDeliveryQuery {
        per_page: Some(101),
        ..Default::default()
    };
    let long = ContentDeliveryQuery {
        q: Some("é".repeat(101)),
        ..ContentDeliveryQuery::default()
    };
    let too_short = ContentDeliveryQuery {
        q: Some("ab".into()),
        ..Default::default()
    };
    let none = ContentDeliveryQuery::default();

    let errors = [
        c.list_delivery_entries("o1", "a1", "blog", &over)
            .await
            .unwrap_err(),
        c.list_delivery_entries("o1", "a1", "blog", &long)
            .await
            .unwrap_err(),
        c.list_delivery_entries("o1", "a1", "blog", &too_short)
            .await
            .unwrap_err(),
        c.list_delivery_entries("o1", "a1", "a/b", &none)
            .await
            .unwrap_err(),
        c.get_delivery_entry("o1", "a1", "blog", "../x", &plain())
            .await
            .unwrap_err(),
        c.get_delivery_entry("o1", "a1", "a/b", "x", &plain())
            .await
            .unwrap_err(),
        c.get_delivery_single("o1", "a1", "a/b", &plain())
            .await
            .unwrap_err(),
        c.get_delivery_sitemap("o1", "a/b").await.unwrap_err(),
        c.create_content_preview_token("o1", "a/b", "e1")
            .await
            .unwrap_err(),
        c.create_content_preview_token("o1", "a1", "a/b")
            .await
            .unwrap_err(),
    ];

    for (i, err) in errors.iter().enumerate() {
        assert!(
            matches!(err, CopepodError::InvalidArgument(_)),
            "call {i}: {err:?}"
        );
    }
}

#[tokio::test]
async fn an_old_slug_is_followed_to_the_new_one() {
    let server = MockServer::start().await;
    let new_path = format!("{C}/delivery/blog/keeping-every-write");
    Mock::given(method("GET"))
        .and(path(format!("{C}/delivery/blog/old-name")))
        .respond_with(
            ResponseTemplate::new(308)
                .insert_header("Location", new_path.as_str())
                .set_body_json(json!({ "moved_to": "keeping-every-write",
                                       "path": "/blog/keeping-every-write" })),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(new_path))
        .and(header("x-api-key", "site-key"))
        .respond_with(ok(post()))
        .expect(1)
        .mount(&server)
        .await;

    let entry = key_client(&server)
        .get_delivery_entry("o1", "a1", "blog", "old-name", &plain())
        .await
        .unwrap();

    assert_eq!(entry.slug.as_deref(), Some("keeping-every-write"));
}

#[tokio::test]
async fn not_found_is_coded() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(404).set_body_json(
                json!({ "code": "content_not_found", "message": "Nothing is here." }),
            ),
        )
        .mount(&server)
        .await;

    let err = visitor(&server)
        .get_delivery_entry("o1", "a1", "blog", "nope", &plain())
        .await
        .unwrap_err();

    assert!(err.is_content_not_found(), "{err:?}");
}

#[tokio::test]
async fn a_preview_token_is_minted_and_never_printed() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{C}/preview-tokens")))
        .and(header("x-api-key", "site-key"))
        .and(body_json(json!({ "entry_id": "e1" })))
        .respond_with(ok(json!({ "token": "tok.sig",
            "url": "https://www.example.com/api/preview?token=tok.sig&path=%2Fblog%2Fa",
            "expires": "2026-12-16T12:30:00Z" })))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);

    let preview = client
        .create_content_preview_token("o1", "a1", "e1")
        .await
        .unwrap();
    client
        .app("o1", "a1")
        .content()
        .preview_token("e1")
        .await
        .unwrap();
    let nobody = visitor(&server)
        .create_content_preview_token("o1", "a1", "e1")
        .await
        .unwrap_err();

    assert_eq!(preview.token, "tok.sig");
    assert!(preview.url.contains("token=tok.sig"));
    assert!(!format!("{preview:?}").contains("tok.sig"));
    assert!(matches!(nobody, CopepodError::Auth(_)), "{nobody:?}");
}

const MEDIA: &str = "/api/platform/orgs/o1/apps/a1/content/delivery/media/m1/1/a.png";

fn at(base: &str) -> CopepodClient {
    CopepodClient::builder().base_url(base).build().unwrap()
}

#[test]
fn media_url_is_absolute_and_keeps_the_base_path() {
    let root = at("https://cms.example.com");
    let nested = at("https://example.com/copepod/");

    assert_eq!(
        root.content_media_url(MEDIA).unwrap(),
        format!("https://cms.example.com{MEDIA}")
    );
    assert_eq!(
        nested.content_media_url(MEDIA).unwrap(),
        format!("https://example.com/copepod{MEDIA}")
    );
    let preview = format!("{MEDIA}?preview=tok.sig&width=400");
    assert_eq!(
        root.app("o1", "a1").content().media_url(&preview).unwrap(),
        format!("https://cms.example.com{preview}")
    );
}

#[test]
fn media_url_refuses_anything_but_a_media_path() {
    let client = at("https://cms.example.com/");
    let prefix = "/api/platform/orgs/o1/apps/a1";
    let bad = [
        String::new(),
        "https://other.example/x.png".into(),
        format!("{prefix}/records/x"),
        format!("{prefix}/records/x?y=/content/delivery/media/"),
        format!("{prefix}/content/delivery/media/../../../records/x"),
        format!("{prefix}/content/delivery/media/%2e%2e/%2E./records/x"),
        format!("{prefix}/content/delivery/media/m1\\..\\x"),
        format!("{prefix}/content/delivery/media/.\t./x"),
        format!("{prefix}/content/delivery/media/"),
        "/api/platform/orgs//apps/a1/content/delivery/media/m1/1/a.png".into(),
        format!("//other.example{MEDIA}"),
    ];

    for path in bad {
        let result = client.content_media_url(&path);
        assert!(
            matches!(result, Err(CopepodError::InvalidArgument(_))),
            "{path:?}: {result:?}"
        );
    }
}

#[test]
fn markdown_media_links_are_made_absolute() {
    let client = at("https://cms.example.com/");
    let abs = format!("https://cms.example.com{MEDIA}");
    let cases = [
        (format!("![A]({MEDIA})"), format!("![A]({abs})")),
        (
            "[docs](/api/platform/orgs/o1/apps/a1/records/x)".into(),
            "[docs](/api/platform/orgs/o1/apps/a1/records/x)".into(),
        ),
        (format!("`({MEDIA})`"), format!("`({abs})`")),
        (
            "![A](https://other.example/x.png)".into(),
            "![A](https://other.example/x.png)".into(),
        ),
        (
            format!("é ![A]({MEDIA} \"Title\") and [B]({MEDIA})\n![C]({MEDIA}"),
            format!("é ![A]({abs} \"Title\") and [B]({abs})\n![C]({abs}"),
        ),
        (format!("plain {MEDIA} text"), format!("plain {MEDIA} text")),
        (String::new(), String::new()),
    ];

    for (input, wanted) in cases {
        assert_eq!(client.absolute_content_media(&input), wanted);
    }
    let scoped = client.app("o1", "a1").content();
    assert_eq!(
        scoped.absolute_media(&format!("({MEDIA})")),
        format!("({abs})")
    );
}

#[tokio::test]
async fn a_preview_token_is_not_sent_without_credentials() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ok(post()))
        .expect(0)
        .mount(&server)
        .await;
    let options = ContentDeliveryOptions {
        preview_token: Some("tok.sig".into()),
        ..Default::default()
    };

    let err = visitor(&server)
        .get_delivery_entry("o1", "a1", "blog", "a", &options)
        .await
        .unwrap_err();
    let single = visitor(&server)
        .get_delivery_single("o1", "a1", "home", &options)
        .await
        .unwrap_err();

    assert!(matches!(err, CopepodError::Auth(_)), "{err:?}");
    assert!(matches!(single, CopepodError::Auth(_)), "{single:?}");
    assert!(!format!("{err:?} {err}").contains("tok.sig"));
}
