//! The Space rule "people who leave keep a copy of what they added".

use copepod_sdk::CopepodClient;
use serde_json::{json, Value};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const APP: &str = "/api/platform/orgs/org/apps/app";

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("user-bearer")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn space(rule: Option<bool>) -> Value {
    let mut space = json!({
        "id": "s1", "app_id": "app", "name": "Home", "kind": "private",
        "owner_user_id": "u1", "created": "2026-12-01T00:00:00Z", "role": "owner"
    });
    if let Some(on) = rule {
        space["leavers_keep_copies"] = json!(on);
    }
    space
}

fn preview(rule: Value) -> Value {
    let mut preview = json!({
        "space_name": "Home", "role": "editor", "inviter_email": null, "member_count": 2,
        "invited_email_masked": "r***@example.com", "created": "2026-12-01T00:00:00Z",
        "expires_at": "2026-12-09T00:00:00Z", "status": "pending"
    });
    if !rule.is_null() {
        preview["leavers_keep_copies"] = rule;
    }
    preview
}

async fn answer(server: &MockServer, verb: &str, at: String, body: Value) {
    Mock::given(method(verb))
        .and(path(at))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

#[tokio::test]
async fn the_rule_is_read_from_a_space_and_is_unknown_on_an_older_server() {
    for rule in [Some(true), Some(false), None] {
        let server = MockServer::start().await;
        answer(&server, "GET", format!("{APP}/spaces/s1"), space(rule)).await;
        let got = client(&server).get_space("org", "app", "s1").await.unwrap();
        assert_eq!(got.space.leavers_keep_copies, rule);
    }
}

#[tokio::test]
async fn the_invite_preview_carries_the_rule_when_the_server_knows_it() {
    for (sent, read) in [(json!(true), Some(true)), (json!(false), Some(false))] {
        let server = MockServer::start().await;
        let at = format!("{APP}/space-invites/preview");
        answer(&server, "POST", at, preview(sent)).await;
        let got = client(&server)
            .preview_space_invite("org", "app", "tok")
            .await
            .unwrap();
        assert_eq!(got.leavers_keep_copies, read);
    }
    let server = MockServer::start().await;
    let at = format!("{APP}/space-invites/preview");
    answer(&server, "POST", at, preview(Value::Null)).await;
    let got = client(&server)
        .preview_space_invite("org", "app", "tok")
        .await
        .unwrap();
    assert_eq!(got.leavers_keep_copies, None);
}

#[tokio::test]
async fn setting_the_rule_patches_the_space_with_the_bearer() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path(format!("{APP}/spaces/s1")))
        .and(header("authorization", "Bearer user-bearer"))
        .and(body_json(json!({"leavers_keep_copies": false})))
        .respond_with(ResponseTemplate::new(200).set_body_json(space(Some(false))))
        .expect(1)
        .mount(&server)
        .await;
    let got = client(&server)
        .set_space_leavers_keep_copies("org", "app", "s1", false)
        .await
        .unwrap();
    assert_eq!(got.leavers_keep_copies, Some(false));
}

#[tokio::test]
async fn refusals_keep_their_code() {
    for (status, code) in [
        (403, "insufficient_role"),
        (404, "space_not_found"),
        (422, "not_private"),
        (503, "space_leaver_rules_upgrading"),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path(format!("{APP}/spaces/s1")))
            .respond_with(
                ResponseTemplate::new(status).set_body_json(json!({"code": code, "message": "m"})),
            )
            .mount(&server)
            .await;
        let error = client(&server)
            .set_space_leavers_keep_copies("org", "app", "s1", true)
            .await
            .unwrap_err();
        assert_eq!(error.api_code(), Some(code));
        assert_eq!(error.api_status(), Some(status));
    }
}
