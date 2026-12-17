//! The sign-in answers of a real Copepod server, which differ from the documented shape:
//! platform sign-in sends a `user` with only `id`, `email` and `name`; app sign-in sends the
//! signed-in person as `record`, with `verified` as 0 or 1.

use copepod_sdk::{AppLoginResult, CopepodClient};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const APP_AUTH: &str = "/api/platform/orgs/o1/apps/a1/auth/users";

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn platform_answer() -> Value {
    json!({ "token": "t1", "refresh_token": "r1",
            "user": { "id": "u1", "email": "admin@fixture.copepod.test", "name": "Admin" } })
}

fn app_answer() -> Value {
    json!({ "token": "t2", "refresh_token": "r2",
            "record": { "id": "p1", "email": "player@fixture.copepod.test", "name": "",
                        "locale": "", "verified": 0, "totp_enabled": 0,
                        "created": "2026-12-17T15:17:34Z", "updated": "2026-12-17T15:17:34Z" } })
}

async fn answer(server: &MockServer, verb: &str, route: &str, body: Value) {
    Mock::given(method(verb))
        .and(path(route))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

#[tokio::test]
async fn platform_login_and_refresh_accept_a_user_without_dates() {
    let server = MockServer::start().await;
    answer(
        &server,
        "POST",
        "/api/platform/auth/login",
        platform_answer(),
    )
    .await;
    answer(
        &server,
        "POST",
        "/api/platform/auth/refresh",
        platform_answer(),
    )
    .await;
    let c = client(&server);

    let login = c.login("admin@fixture.copepod.test", "pw").await.unwrap();
    assert_eq!(login.user.email, "admin@fixture.copepod.test");
    assert!(!login.user.verified);
    let refreshed = c.refresh().await.unwrap();
    assert_eq!(refreshed.user.id, "u1");
}

#[tokio::test]
async fn app_login_reads_the_record_the_server_sends() {
    let server = MockServer::start().await;
    answer(
        &server,
        "POST",
        &format!("{APP_AUTH}/auth-with-password"),
        app_answer(),
    )
    .await;
    let c = client(&server);

    let AppLoginResult::Success(resp) = c
        .app_login("o1", "a1", "users", "player", "pw")
        .await
        .unwrap()
    else {
        panic!("expected a session");
    };
    assert_eq!(resp.token, "t2");
    assert_eq!(resp.user.id, "p1");
    assert_eq!(resp.user.email, "player@fixture.copepod.test");
    assert!(!resp.user.verified);
}

#[tokio::test]
async fn app_refresh_reads_the_record_the_server_sends() {
    let server = MockServer::start().await;
    answer(
        &server,
        "POST",
        &format!("{APP_AUTH}/auth-with-password"),
        app_answer(),
    )
    .await;
    answer(
        &server,
        "POST",
        &format!("{APP_AUTH}/auth-refresh"),
        app_answer(),
    )
    .await;
    let c = client(&server);
    c.app_login("o1", "a1", "users", "player", "pw")
        .await
        .unwrap();

    let resp = c.app_refresh("o1", "a1", "users").await.unwrap();
    assert_eq!(resp.user.email, "player@fixture.copepod.test");
}

#[tokio::test]
async fn a_verified_user_reads_as_true_whether_sent_as_a_bool_or_a_number() {
    let server = MockServer::start().await;
    let mut body = app_answer();
    body["record"]["verified"] = json!(1);
    answer(
        &server,
        "POST",
        &format!("{APP_AUTH}/auth-with-password"),
        body,
    )
    .await;
    let c = client(&server);
    let AppLoginResult::Success(resp) = c
        .app_login("o1", "a1", "users", "player", "pw")
        .await
        .unwrap()
    else {
        panic!("expected a session");
    };
    assert!(resp.user.verified);
}
