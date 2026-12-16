//! Content entries, drafts, publishing and versions (copepod reference.md §5, §7).

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use copepod_sdk::{
    ContentEntriesQuery, ContentEntryState, ContentPublishRequest, CopepodClient, CopepodError,
};
use serde_json::{json, Value};
use wiremock::matchers::{any, body_json, header, method, path, query_param};
use wiremock::{Mock, MockBuilder, MockServer, ResponseTemplate};

const C: &str = "/api/platform/orgs/o1/apps/a1/content";

fn key_client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .api_key("cms-key")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn entry(rev: i64) -> Value {
    json!({ "id": "e1", "type": "blog", "state": "live", "slug": "hello",
            "draft": { "title": "Hello again" }, "has_changes": true,
            "live": { "version": 3, "published_at": "2026-12-03T11:20:00Z", "data": { "title": "Hello" } },
            "rev": rev, "schedule": null, "problems": [], "warnings": [],
            "created": "2026-11-26T09:12:00Z", "created_by": "usr_1",
            "updated": "2026-12-14T16:20:00Z", "updated_by": "key:k1", "updated_by_name": "Import key" })
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// A mock of `verb C/suffix` that needs the API key.
fn route(verb: &str, suffix: &str) -> MockBuilder {
    Mock::given(method(verb))
        .and(path(format!("{C}{suffix}")))
        .and(header("x-api-key", "cms-key"))
}

fn soon() -> DateTime<Utc> {
    let at = Utc::now() + TimeDelta::hours(2);
    DateTime::from_timestamp(at.timestamp(), 0).unwrap()
}

#[tokio::test]
async fn save_draft_sends_rev_and_data_and_reads_the_entry() {
    let server = MockServer::start().await;
    route("PUT", "/entries/e1/draft")
        .and(body_json(
            json!({ "rev": 14, "data": { "title": "Hello again" } }),
        ))
        .respond_with(ok(entry(15)))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);
    let data = json!({ "title": "Hello again" });

    let saved = client
        .save_content_draft("o1", "a1", "e1", 14, &data)
        .await
        .unwrap();
    let scoped = client.app("o1", "a1").content();

    assert_eq!(scoped.save_draft("e1", 14, &data).await.unwrap(), saved);
    assert_eq!(saved.rev, 15);
    assert_eq!(saved.type_name, "blog");
    assert_eq!(saved.state, ContentEntryState::Live);
    assert_eq!(saved.live.as_ref().unwrap().version, 3);
    assert_eq!(saved.updated_by_name, "Import key");
}

#[tokio::test]
async fn a_stale_rev_says_who_saved_first() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path(format!("{C}/entries/e1/draft")))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "status": 409, "code": "content_revision_conflict", "error": "content_revision_conflict",
            "message": "Carlo changed this at 16:22.",
            "details": { "rev": 15, "updated": "2026-12-14T16:22:00Z", "updated_by_name": "Carlo" } })))
        .mount(&server)
        .await;

    let err = key_client(&server)
        .save_content_draft("o1", "a1", "e1", 14, &json!({}))
        .await
        .unwrap_err();

    assert!(err.is_content_revision_conflict());
    let who = err.content_revision_conflict_details().unwrap();
    assert_eq!(who.rev, 15);
    assert_eq!(who.updated_by_name, "Carlo");
}

#[tokio::test]
async fn list_entries_sends_the_query_and_reads_counts() {
    let server = MockServer::start().await;
    route("GET", "/types/blog/entries")
        .and(query_param("status", "drafts"))
        .and(query_param("q", "a&b c"))
        .and(query_param("page", "2"))
        .and(query_param("per_page", "100"))
        .and(query_param("sort", "-title"))
        .respond_with(ok(json!({
            "items": [ { "id": "e1", "title": "Hello", "slug": "hello", "state": "taken_down",
                         "has_changes": true, "changes": 3, "path": "/blog/hello",
                         "live_version": null, "schedule": null, "taken_down_at": "2026-12-01T10:00:00Z",
                         "review_state": null, "updated": "2026-12-14T16:20:00Z",
                         "updated_by_name": "Carlo" } ],
            "page": 2, "per_page": 100, "total_items": 101, "total_pages": 2,
            "counts": { "all": 101, "live": 4, "drafts": 2, "review": 0, "scheduled": 1, "taken_down": 1 } })))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);
    let query = ContentEntriesQuery {
        status: Some("drafts".into()),
        q: Some("a&b c".into()),
        page: Some(2),
        per_page: Some(100),
        sort: Some("-title".into()),
    };

    let list = client
        .list_content_entries("o1", "a1", "blog", &query)
        .await
        .unwrap();
    let scoped = client.app("o1", "a1").content();

    assert_eq!(scoped.list_entries("blog", &query).await.unwrap(), list);
    assert_eq!(list.items[0].state, ContentEntryState::TakenDown);
    assert_eq!(list.items[0].changes, 3);
    assert_eq!(list.total_items, 101);
    assert_eq!(list.counts.scheduled, 1);
}

#[tokio::test]
async fn an_unset_query_sends_nothing_and_a_newer_state_still_decodes() {
    let server = MockServer::start().await;
    let mut body = entry(1);
    body["state"] = json!("archived");
    route("GET", "/entries/e1")
        .respond_with(ok(body))
        .mount(&server)
        .await;
    route("GET", "/types/blog/entries")
        .respond_with(ok(json!({ "items": [], "page": 1, "per_page": 20,
                                 "total_items": 0, "total_pages": 0 })))
        .mount(&server)
        .await;
    let client = key_client(&server);

    client
        .list_content_entries("o1", "a1", "blog", &ContentEntriesQuery::default())
        .await
        .unwrap();
    let found = client.get_content_entry("o1", "a1", "e1").await.unwrap();
    let scoped = client.app("o1", "a1").content();

    assert_eq!(found.state, ContentEntryState::Unknown);
    assert_eq!(scoped.get_entry("e1").await.unwrap(), found);
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests[0].url.query(), None);
}

#[tokio::test]
async fn create_entry_sends_data_and_the_idempotency_key() {
    let server = MockServer::start().await;
    route("POST", "/types/blog/entries")
        .and(header("idempotency-key", "import:blog.1"))
        .and(body_json(json!({ "data": { "title": "T" } })))
        .respond_with(ResponseTemplate::new(201).set_body_json(entry(1)))
        .expect(2)
        .mount(&server)
        .await;
    route("POST", "/types/team/entries")
        .respond_with(ResponseTemplate::new(201).set_body_json(entry(1)))
        .expect(1)
        .mount(&server)
        .await;
    let client = key_client(&server);
    let data = json!({ "title": "T" });
    let scoped = client.app("o1", "a1").content();

    let made = client
        .create_content_entry("o1", "a1", "blog", &data, Some("import:blog.1"))
        .await
        .unwrap();
    scoped
        .create_entry("blog", &data, Some("import:blog.1"))
        .await
        .unwrap();
    scoped.create_entry("team", &data, None).await.unwrap();

    assert_eq!(made.id, "e1");
    let requests = server.received_requests().await.unwrap();
    assert!(!requests[2].headers.contains_key("idempotency-key"));
}

#[tokio::test]
async fn discard_cancel_and_delete_send_the_rev_in_the_query() {
    let server = MockServer::start().await;
    for suffix in ["/entries/e1/draft", "/entries/e1/schedule"] {
        route("DELETE", suffix)
            .and(query_param("rev", "14"))
            .respond_with(ok(entry(15)))
            .expect(2)
            .mount(&server)
            .await;
    }
    route("DELETE", "/entries/e1")
        .and(query_param("rev", "14"))
        .respond_with(ResponseTemplate::new(204))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);
    let scoped = client.app("o1", "a1").content();

    let discarded = client
        .discard_content_draft("o1", "a1", "e1", 14)
        .await
        .unwrap();
    let cancelled = client
        .cancel_content_schedule("o1", "a1", "e1", 14)
        .await
        .unwrap();
    client
        .delete_content_entry("o1", "a1", "e1", 14)
        .await
        .unwrap();
    scoped.discard_draft("e1", 14).await.unwrap();
    scoped.cancel_schedule("e1", 14).await.unwrap();
    scoped.delete_entry("e1", 14).await.unwrap();

    assert_eq!((discarded.rev, cancelled.rev), (15, 15));
}

#[tokio::test]
async fn publish_sends_only_what_is_set() {
    let server = MockServer::start().await;
    let at = soon();
    route("POST", "/entries/e1/publish")
        .and(body_json(json!({ "rev": 14 })))
        .respond_with(ok(entry(15)))
        .expect(1)
        .mount(&server)
        .await;
    let later = json!({ "rev": 15, "note": "n",
                        "at": at.to_rfc3339_opts(SecondsFormat::Secs, true) });
    let mut scheduled = entry(16);
    scheduled["schedule"] =
        json!({ "action": "publish", "at": "2026-12-18T09:00:00Z", "error": null });
    route("POST", "/entries/e1/publish")
        .and(body_json(later))
        .respond_with(ok(scheduled))
        .expect(1)
        .mount(&server)
        .await;
    let client = key_client(&server);
    let now = ContentPublishRequest {
        rev: 14,
        note: None,
        at: None,
    };
    let then = ContentPublishRequest {
        rev: 15,
        note: Some("n".into()),
        at: Some(at),
    };

    client
        .publish_content_entry("o1", "a1", "e1", &now)
        .await
        .unwrap();
    let waiting = client
        .app("o1", "a1")
        .content()
        .publish("e1", &then)
        .await
        .unwrap();

    assert_eq!(waiting.schedule.unwrap().action, "publish");
}

#[tokio::test]
async fn publish_with_problems_lists_them() {
    let server = MockServer::start().await;
    route("POST", "/entries/e1/publish")
        .respond_with(ResponseTemplate::new(422).set_body_json(json!({
            "code": "content_invalid", "message": "m", "details": { "problems": [
                { "field": "sections.0.heading", "code": "required", "message": "Heading is required." } ] } })))
        .mount(&server)
        .await;
    let request = ContentPublishRequest {
        rev: 1,
        note: None,
        at: None,
    };

    let err = key_client(&server)
        .publish_content_entry("o1", "a1", "e1", &request)
        .await
        .unwrap_err();

    assert!(err.is_content_invalid());
    assert_eq!(
        err.content_problems().unwrap()[0].field,
        "sections.0.heading"
    );
}

#[tokio::test]
async fn unpublish_sends_at_in_utc_only_when_given() {
    let server = MockServer::start().await;
    let at = soon();
    route("POST", "/entries/e1/unpublish")
        .and(body_json(json!({ "rev": 14 })))
        .respond_with(ok(entry(15)))
        .expect(1)
        .mount(&server)
        .await;
    route("POST", "/entries/e1/unpublish")
        .and(body_json(
            json!({ "rev": 15, "at": at.to_rfc3339_opts(SecondsFormat::Secs, true) }),
        ))
        .respond_with(ok(entry(16)))
        .expect(1)
        .mount(&server)
        .await;
    let client = key_client(&server);

    client
        .unpublish_content_entry("o1", "a1", "e1", 14, None)
        .await
        .unwrap();
    let waiting = client
        .app("o1", "a1")
        .content()
        .unpublish("e1", 15, Some(at))
        .await
        .unwrap();

    assert_eq!(waiting.rev, 16);
}

#[tokio::test]
async fn duplicate_reads_the_new_entry() {
    let server = MockServer::start().await;
    route("POST", "/entries/e1/duplicate")
        .respond_with(ResponseTemplate::new(201).set_body_json(entry(1)))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);

    let copy = client
        .duplicate_content_entry("o1", "a1", "e1")
        .await
        .unwrap();
    client
        .app("o1", "a1")
        .content()
        .duplicate("e1")
        .await
        .unwrap();

    assert_eq!(copy.rev, 1);
}

#[tokio::test]
async fn versions_are_listed_read_and_restored() {
    let server = MockServer::start().await;
    let row = json!({ "version": 3, "note": "Typos", "published_at": "2026-12-03T11:20:00Z",
                      "published_by_name": "Carlo" });
    let mut listed = row.clone();
    listed["live"] = json!(true);
    let mut one = row;
    one["data"] = json!({ "title": "Hello" });
    route("GET", "/entries/e1/versions")
        .respond_with(ok(json!({ "items": [listed] })))
        .expect(2)
        .mount(&server)
        .await;
    route("GET", "/entries/e1/versions/3")
        .respond_with(ok(one))
        .expect(2)
        .mount(&server)
        .await;
    route("POST", "/entries/e1/versions/3/restore")
        .and(body_json(json!({ "rev": 14 })))
        .respond_with(ok(entry(15)))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);
    let scoped = client.app("o1", "a1").content();

    let list = client
        .list_content_versions("o1", "a1", "e1")
        .await
        .unwrap();
    let version = client
        .get_content_version("o1", "a1", "e1", 3)
        .await
        .unwrap();
    let restored = client
        .restore_content_version("o1", "a1", "e1", 3, 14)
        .await
        .unwrap();
    scoped.list_versions("e1").await.unwrap();
    scoped.get_version("e1", 3).await.unwrap();
    scoped.restore_version("e1", 3, 14).await.unwrap();

    assert!(list.items[0].live);
    assert_eq!(version.data["title"], "Hello");
    assert_eq!(restored.rev, 15);
}

#[tokio::test]
async fn a_session_client_sends_the_bearer_and_no_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/entries/e1")))
        .and(header("authorization", "Bearer admin-token"))
        .respond_with(ok(entry(1)))
        .expect(1)
        .mount(&server)
        .await;
    let client = CopepodClient::builder()
        .base_url(server.uri())
        .token("admin-token")
        .api_key("cms-key")
        .auto_refresh(false)
        .build()
        .unwrap();

    client.get_content_entry("o1", "a1", "e1").await.unwrap();

    let requests = server.received_requests().await.unwrap();
    assert!(!requests[0].headers.contains_key("x-api-key"));
}

#[tokio::test]
async fn bad_arguments_are_refused_before_sending() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ok(entry(1)))
        .expect(0)
        .mount(&server)
        .await;
    let c = key_client(&server);
    let id = "a/b";
    let data = json!({});
    let publish = |at| ContentPublishRequest {
        rev: 1,
        note: None,
        at,
    };
    let past = Some(Utc::now() - TimeDelta::minutes(1));
    let too_close = Some(Utc::now() + TimeDelta::seconds(30));
    let too_many = ContentEntriesQuery {
        per_page: Some(101),
        ..Default::default()
    };
    let none = ContentEntriesQuery::default();
    let long = "k".repeat(161);

    let errors: Vec<CopepodError> = vec![
        c.list_content_entries("o1", "a1", id, &none)
            .await
            .unwrap_err(),
        c.list_content_entries("o1", "a1", "blog", &too_many)
            .await
            .unwrap_err(),
        c.create_content_entry("o1", "a1", id, &data, None)
            .await
            .unwrap_err(),
        c.create_content_entry("o1", "a1", "blog", &data, Some(""))
            .await
            .unwrap_err(),
        c.create_content_entry("o1", "a1", "blog", &data, Some("a b"))
            .await
            .unwrap_err(),
        c.create_content_entry("o1", "a1", "blog", &data, Some(&long))
            .await
            .unwrap_err(),
        c.get_content_entry("o1", "a1", id).await.unwrap_err(),
        c.save_content_draft("o1", "a1", id, 1, &data)
            .await
            .unwrap_err(),
        c.discard_content_draft("o1", "a1", id, 1)
            .await
            .unwrap_err(),
        c.publish_content_entry("o1", "a1", id, &publish(None))
            .await
            .unwrap_err(),
        c.publish_content_entry("o1", "a1", "e1", &publish(past))
            .await
            .unwrap_err(),
        c.publish_content_entry("o1", "a1", "e1", &publish(too_close))
            .await
            .unwrap_err(),
        c.cancel_content_schedule("o1", "a1", id, 1)
            .await
            .unwrap_err(),
        c.unpublish_content_entry("o1", "a1", id, 1, None)
            .await
            .unwrap_err(),
        c.unpublish_content_entry("o1", "a1", "e1", 1, past)
            .await
            .unwrap_err(),
        c.duplicate_content_entry("o1", "a1", id).await.unwrap_err(),
        c.delete_content_entry("o1", "a1", id, 1).await.unwrap_err(),
        c.list_content_versions("o1", "a1", id).await.unwrap_err(),
        c.get_content_version("o1", "a1", id, 1).await.unwrap_err(),
        c.get_content_version("o1", "a1", "e1", 0)
            .await
            .unwrap_err(),
        c.restore_content_version("o1", "a1", id, 1, 1)
            .await
            .unwrap_err(),
        c.restore_content_version("o1", "a1", "e1", 0, 1)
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
