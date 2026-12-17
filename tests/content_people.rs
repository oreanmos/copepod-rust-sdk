//! Writers, publishers, invitations and review (copepod T70, reference.md §11).

use copepod_sdk::{
    ContentEntryState, ContentMemberRole, CopepodClient, CopepodError, CONTENT_INVITE_INVALID_CODE,
};
use serde_json::{json, Value};
use wiremock::matchers::{any, body_json, header, method, path};
use wiremock::{Mock, MockBuilder, MockServer, ResponseTemplate};

const C: &str = "/api/platform/orgs/o1/apps/a1/content";

fn key_client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .api_key("test-key")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn session_client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("writer-token")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// A mock of `verb C/suffix` that needs the API key.
fn route(verb: &str, suffix: &str) -> MockBuilder {
    Mock::given(method(verb))
        .and(path(format!("{C}{suffix}")))
        .and(header("x-api-key", "test-key"))
}

fn entry(rev: i64, review: Value) -> Value {
    json!({ "id": "e1", "type": "blog", "state": "draft", "slug": null,
            "draft": { "title": "Hello" }, "has_changes": true,
            "review_state": review["state"], "review": review,
            "rev": rev, "schedule": null, "problems": [], "warnings": [],
            "created": "2026-11-26T09:12:00Z", "created_by": "usr_1",
            "updated": "2026-12-14T16:20:00Z", "updated_by": "usr_2", "updated_by_name": "Writer" })
}

fn member(role: &str) -> Value {
    json!({ "user_id": "usr_2", "email": "writer@fixture.copepod.test", "name": "Writer",
            "role": role, "since": "2026-12-10T08:00:00Z" })
}

fn invite() -> Value {
    json!({ "id": "inv_1", "email": "new@fixture.copepod.test", "role": "writer",
            "expires": "2026-12-24T08:00:00Z" })
}

#[tokio::test]
async fn submit_sends_rev_and_note_and_reads_the_review() {
    let server = MockServer::start().await;
    let review = json!({ "state": "submitted", "note": "Ready when you are.",
                         "by_name": "Writer", "at": "2026-12-14T16:20:00Z" });
    route("POST", "/entries/e1/submit")
        .and(body_json(
            json!({ "rev": 14, "note": "Ready when you are." }),
        ))
        .respond_with(ok(entry(15, review)))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);

    let sent = client
        .submit_content_entry("o1", "a1", "e1", 14, "Ready when you are.")
        .await
        .unwrap();
    let scoped = client
        .app("o1", "a1")
        .content()
        .submit("e1", 14, "Ready when you are.")
        .await
        .unwrap();

    assert_eq!(scoped, sent);
    assert_eq!(sent.rev, 15);
    assert_eq!(sent.state, ContentEntryState::Draft);
    assert_eq!(sent.review_state.as_deref(), Some("submitted"));
    let review = sent.review.unwrap();
    assert_eq!(review.state, "submitted");
    assert_eq!(review.note.as_deref(), Some("Ready when you are."));
    assert_eq!(review.by_name.as_deref(), Some("Writer"));
    assert!(review.at.is_some());
}

#[tokio::test]
async fn send_back_posts_to_send_back_and_an_entry_without_review_reads_none() {
    let server = MockServer::start().await;
    let review = json!({ "state": "sent_back", "note": "Shorter title.",
                         "by_name": "Publisher", "at": "2026-12-14T17:00:00Z" });
    route("POST", "/entries/e1/send-back")
        .and(body_json(json!({ "rev": 15, "note": "Shorter title." })))
        .respond_with(ok(entry(16, review)))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);

    let back = client
        .send_back_content_entry("o1", "a1", "e1", 15, "Shorter title.")
        .await
        .unwrap();
    let scoped = client
        .app("o1", "a1")
        .content()
        .send_back("e1", 15, "Shorter title.")
        .await
        .unwrap();

    assert_eq!(scoped, back);
    assert_eq!(back.review.unwrap().state, "sent_back");

    // An entry from a server that sends no `review` at all still reads.
    let plain: copepod_sdk::ContentEntry = serde_json::from_value(entry(1, Value::Null)).unwrap();
    assert!(plain.review.is_none());
    let mut old = entry(1, Value::Null);
    old.as_object_mut().unwrap().remove("review");
    let old: copepod_sdk::ContentEntry = serde_json::from_value(old).unwrap();
    assert!(old.review.is_none());
}

#[tokio::test]
async fn members_are_listed_with_their_invitations() {
    let server = MockServer::start().await;
    route("GET", "/members")
        .respond_with(ok(
            json!({ "items": [member("writer"), member("publisher")], "invites": [invite()] }),
        ))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);

    let list = client.list_content_members("o1", "a1").await.unwrap();
    let scoped = client
        .app("o1", "a1")
        .content()
        .list_members()
        .await
        .unwrap();

    assert_eq!(scoped, list);
    assert_eq!(list.items.len(), 2);
    assert_eq!(list.items[0].role, ContentMemberRole::Writer);
    assert_eq!(list.items[1].role, ContentMemberRole::Publisher);
    assert_eq!(list.items[0].email, "writer@fixture.copepod.test");
    assert_eq!(list.invites.len(), 1);
    assert_eq!(list.invites[0].id, "inv_1");
    assert_eq!(list.invites[0].role, ContentMemberRole::Writer);
}

#[tokio::test]
async fn a_list_without_invites_does_not_decode() {
    let server = MockServer::start().await;
    route("GET", "/members")
        .respond_with(ok(json!({ "items": [] })))
        .mount(&server)
        .await;

    let err = key_client(&server)
        .list_content_members("o1", "a1")
        .await
        .unwrap_err();

    assert!(matches!(err, CopepodError::Http(_)), "{err:?}");
}

#[tokio::test]
async fn invite_posts_email_and_role_and_never_reads_a_token() {
    let server = MockServer::start().await;
    route("POST", "/members/invites")
        .and(body_json(
            json!({ "email": "new@fixture.copepod.test", "role": "writer" }),
        ))
        .respond_with(ResponseTemplate::new(201).set_body_json(invite()))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);

    let made = client
        .invite_content_member(
            "o1",
            "a1",
            "new@fixture.copepod.test",
            ContentMemberRole::Writer,
        )
        .await
        .unwrap();
    let scoped = client
        .app("o1", "a1")
        .content()
        .invite_member("new@fixture.copepod.test", ContentMemberRole::Writer)
        .await
        .unwrap();

    assert_eq!(scoped, made);
    assert_eq!(made.id, "inv_1");
    assert_eq!(made.email, "new@fixture.copepod.test");
    assert_eq!(made.role, ContentMemberRole::Writer);
}

#[tokio::test]
async fn revoke_set_role_and_remove_use_their_routes() {
    let server = MockServer::start().await;
    route("DELETE", "/members/invites/inv_1")
        .respond_with(ResponseTemplate::new(204))
        .expect(2)
        .mount(&server)
        .await;
    route("PATCH", "/members/usr_2")
        .and(body_json(json!({ "role": "publisher" })))
        .respond_with(ok(member("publisher")))
        .expect(2)
        .mount(&server)
        .await;
    route("DELETE", "/members/usr_2")
        .respond_with(ResponseTemplate::new(204))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);
    let scoped = client.app("o1", "a1").content();

    client
        .revoke_content_invite("o1", "a1", "inv_1")
        .await
        .unwrap();
    scoped.revoke_invite("inv_1").await.unwrap();
    let changed = client
        .set_content_member_role("o1", "a1", "usr_2", ContentMemberRole::Publisher)
        .await
        .unwrap();
    scoped
        .set_member_role("usr_2", ContentMemberRole::Publisher)
        .await
        .unwrap();
    client
        .remove_content_member("o1", "a1", "usr_2")
        .await
        .unwrap();
    scoped.remove_member("usr_2").await.unwrap();

    assert_eq!(changed.role, ContentMemberRole::Publisher);
    assert_eq!(changed.user_id, "usr_2");
}

#[tokio::test]
async fn accept_posts_with_the_bearer_and_reads_where_the_person_writes() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/platform/content-invites/tok_abc/accept"))
        .and(header("authorization", "Bearer writer-token"))
        .respond_with(ok(
            json!({ "org_id": "o1", "app_id": "a1", "role": "publisher" }),
        ))
        .expect(1)
        .mount(&server)
        .await;

    let accepted = session_client(&server)
        .accept_content_invite("tok_abc")
        .await
        .unwrap();

    assert_eq!(accepted.org_id, "o1");
    assert_eq!(accepted.app_id, "a1");
    assert_eq!(accepted.role, ContentMemberRole::Publisher);
    let requests = server.received_requests().await.unwrap();
    assert!(!requests[0].headers.contains_key("x-api-key"));
}

#[tokio::test]
async fn my_content_apps_lists_the_apps_of_the_signed_in_person() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/platform/me/content-apps"))
        .and(header("authorization", "Bearer writer-token"))
        .respond_with(ok(json!({ "items": [
            { "org_id": "o1", "org_name": "Acme", "app_id": "a1", "app_name": "Blog", "role": "writer" }
        ] })))
        .expect(1)
        .mount(&server)
        .await;

    let apps = session_client(&server).my_content_apps().await.unwrap();

    assert_eq!(apps.items.len(), 1);
    assert_eq!(apps.items[0].org_name, "Acme");
    assert_eq!(apps.items[0].app_name, "Blog");
    assert_eq!(apps.items[0].role, ContentMemberRole::Writer);
}

#[tokio::test]
async fn the_two_calls_of_the_invited_person_need_a_dashboard_session() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ok(json!({})))
        .expect(0)
        .mount(&server)
        .await;
    let by_key = key_client(&server);

    let accept = by_key.accept_content_invite("tok_abc").await.unwrap_err();
    let apps = by_key.my_content_apps().await.unwrap_err();

    assert!(matches!(accept, CopepodError::Auth(_)), "{accept:?}");
    assert!(matches!(apps, CopepodError::Auth(_)), "{apps:?}");
}

#[tokio::test]
async fn an_invalid_invitation_is_a_400_with_its_code() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/platform/content-invites/tok_old/accept"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "status": 400, "code": "content_invite_invalid", "error": "content_invite_invalid",
            "message": "This invitation has expired or was already used." })))
        .mount(&server)
        .await;

    let err = session_client(&server)
        .accept_content_invite("tok_old")
        .await
        .unwrap_err();

    assert!(err.is_content_invite_invalid(), "{err:?}");
    assert!(!err.is_content_invite_wrong_account());
    assert_eq!(err.api_status(), Some(400));
    assert_eq!(CONTENT_INVITE_INVALID_CODE, "content_invite_invalid");
}

#[tokio::test]
async fn bad_arguments_are_refused_before_sending() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ok(json!({})))
        .expect(0)
        .mount(&server)
        .await;
    let c = key_client(&server);
    let s = session_client(&server);
    let id = "a/b";
    let writer = ContentMemberRole::Writer;

    let errors: Vec<CopepodError> = vec![
        c.list_content_members("o/1", "a1").await.unwrap_err(),
        c.invite_content_member("o1", "a1", "not an email", writer)
            .await
            .unwrap_err(),
        c.invite_content_member("o1", "a1", "a@b.test", ContentMemberRole::Unknown)
            .await
            .unwrap_err(),
        c.revoke_content_invite("o1", "a1", id).await.unwrap_err(),
        c.set_content_member_role("o1", "a1", id, writer)
            .await
            .unwrap_err(),
        c.set_content_member_role("o1", "a1", "usr_2", ContentMemberRole::Unknown)
            .await
            .unwrap_err(),
        c.remove_content_member("o1", "a1", id).await.unwrap_err(),
        s.accept_content_invite(id).await.unwrap_err(),
        s.accept_content_invite("").await.unwrap_err(),
        c.submit_content_entry("o1", "a1", id, 1, "")
            .await
            .unwrap_err(),
        c.send_back_content_entry("o1", "a1", id, 1, "")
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
async fn a_session_client_sends_the_bearer_on_member_routes() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{C}/members")))
        .and(header("authorization", "Bearer writer-token"))
        .respond_with(ok(json!({ "items": [], "invites": [] })))
        .expect(1)
        .mount(&server)
        .await;

    session_client(&server)
        .list_content_members("o1", "a1")
        .await
        .unwrap();

    let requests = server.received_requests().await.unwrap();
    assert!(!requests[0].headers.contains_key("x-api-key"));
}
