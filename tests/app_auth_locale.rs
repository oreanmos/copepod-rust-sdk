//! RED tests for multi-app-operations S11 section G: per-language auth mails
//! (server contract: `locale` on register in `helpers.rs::RegisterRequest`, on
//! the mail requests in `app_auth_verify.rs` / `app_auth_email_change.rs` /
//! `app_auth_magic_link.rs`, and `PATCH .../auth/{collection}/me` in
//! `app_auth_me.rs::UpdateMeRequest`; BCP 47 rule in
//! `copepod-core/src/services/locale.rs::normalize_locale` at 639600ca).

use copepod_sdk::{AppRegisterRequest, CopepodClient, CopepodError, UpdateMeRequest};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const AUTH: &str = "/api/platform/orgs/o1/apps/a1/auth/users";

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("app-token")
        .auto_refresh(false)
        .build()
        .unwrap()
}

#[tokio::test]
async fn app_register_sends_locale_in_the_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{AUTH}/register")))
        .and(body_json(json!({
            "email": "me@example.com",
            "password": "hunter2hunter2",
            "locale": "pt-br"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "token": "tok",
            "refresh_token": "ref",
            "record": {"id": "u1", "email": "me@example.com", "locale": "pt-br"}
        })))
        .expect(1)
        .mount(&server)
        .await;

    let body = AppRegisterRequest {
        email: "me@example.com".to_string(),
        password: "hunter2hunter2".to_string(),
        locale: Some("pt-br".to_string()),
        ..Default::default()
    };
    let response = client(&server)
        .app_register("o1", "a1", "users", &body)
        .await
        .unwrap();
    assert_eq!(response.token, "tok");
}

#[tokio::test]
async fn app_register_rejects_an_invalid_locale_client_side() {
    let server = MockServer::start().await;
    // No mock mounted: any network attempt fails differently.
    let body = AppRegisterRequest {
        email: "me@example.com".to_string(),
        password: "hunter2hunter2".to_string(),
        locale: Some("not a locale!".to_string()),
        ..Default::default()
    };
    let err = client(&server)
        .app_register("o1", "a1", "users", &body)
        .await
        .unwrap_err();
    assert!(
        matches!(err, CopepodError::InvalidArgument(_)),
        "an invalid locale must be refused with InvalidArgument, got {err:?}"
    );
}

#[tokio::test]
async fn request_password_reset_with_locale_sends_locale_for_that_mail_only() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{AUTH}/request-password-reset")))
        .and(body_json(
            json!({ "email": "me@example.com", "locale": "de" }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "message": "sent" })))
        .expect(1)
        .mount(&server)
        .await;

    client(&server)
        .request_password_reset_with_locale("o1", "a1", "users", "me@example.com", Some("de"))
        .await
        .unwrap();
}

#[tokio::test]
async fn request_verification_with_locale_sends_locale_for_that_mail_only() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{AUTH}/request-verification")))
        .and(body_json(
            json!({ "email": "me@example.com", "locale": "fr" }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "message": "sent" })))
        .expect(1)
        .mount(&server)
        .await;

    client(&server)
        .request_verification_with_locale("o1", "a1", "users", "me@example.com", Some("fr"))
        .await
        .unwrap();
}

#[tokio::test]
async fn request_email_change_with_locale_sends_locale_for_that_mail_only() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{AUTH}/request-email-change")))
        .and(header("Authorization", "Bearer app-token"))
        .and(body_json(
            json!({ "new_email": "new@example.com", "locale": "es" }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "message": "sent" })))
        .expect(1)
        .mount(&server)
        .await;

    client(&server)
        .request_email_change_with_locale("o1", "a1", "users", "new@example.com", Some("es"))
        .await
        .unwrap();
}

#[tokio::test]
async fn request_magic_link_sends_locale_for_that_mail_only() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{AUTH}/magic-link")))
        .and(body_json(
            json!({ "email": "me@example.com", "locale": "it" }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "message": "sent" })))
        .expect(1)
        .mount(&server)
        .await;

    client(&server)
        .request_magic_link("o1", "a1", "users", "me@example.com", Some("it"))
        .await
        .unwrap();
}

#[tokio::test]
async fn mail_requests_reject_an_invalid_locale_client_side() {
    let server = MockServer::start().await;
    let client = client(&server);
    // "e" is a one-letter language subtag: outside BCP 47 as Copepod validates it.
    for call in [
        0, // password reset
        1, // verification
        2, // email change
        3, // magic link
    ] {
        let result = match call {
            0 => client
                .request_password_reset_with_locale(
                    "o1",
                    "a1",
                    "users",
                    "me@example.com",
                    Some("e"),
                )
                .await
                .map(|_| ()),
            1 => client
                .request_verification_with_locale("o1", "a1", "users", "me@example.com", Some("e"))
                .await
                .map(|_| ()),
            2 => client
                .request_email_change_with_locale("o1", "a1", "users", "new@example.com", Some("e"))
                .await
                .map(|_| ()),
            _ => client
                .request_magic_link("o1", "a1", "users", "me@example.com", Some("e"))
                .await
                .map(|_| ()),
        };
        let err = result.unwrap_err();
        assert!(
            matches!(err, CopepodError::InvalidArgument(_)),
            "mail request {call} with locale \"e\" must be refused with InvalidArgument, got {err:?}"
        );
    }
}

#[tokio::test]
async fn update_me_patches_locale_with_the_app_user_bearer() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path(format!("{AUTH}/me")))
        .and(header("Authorization", "Bearer app-token"))
        .and(body_json(json!({ "locale": "pt-br" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "u1",
            "email": "me@example.com",
            "locale": "pt-br"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let record = client(&server)
        .update_me(
            "o1",
            "a1",
            "users",
            &UpdateMeRequest {
                locale: Some("pt-br".to_string()),
            },
        )
        .await
        .unwrap();
    assert_eq!(record["locale"], json!("pt-br"));
}

#[tokio::test]
async fn update_me_rejects_an_invalid_locale_client_side() {
    let server = MockServer::start().await;
    let err = client(&server)
        .update_me(
            "o1",
            "a1",
            "users",
            &UpdateMeRequest {
                locale: Some("way-too-long-a-locale-tag-to-be-valid-x".to_string()),
            },
        )
        .await
        .unwrap_err();
    assert!(
        matches!(err, CopepodError::InvalidArgument(_)),
        "an over-long locale must be refused with InvalidArgument, got {err:?}"
    );
}

#[tokio::test]
async fn update_me_maps_422_invalid_locale_from_the_server() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path(format!("{AUTH}/me")))
        .and(header("Authorization", "Bearer app-token"))
        .respond_with(ResponseTemplate::new(422).set_body_json(json!({
            "status": 422,
            "code": "invalid_locale",
            "error": "invalid_locale",
            "message": "invalid locale: xyz!"
        })))
        .expect(1)
        .mount(&server)
        .await;

    // A syntactically fine tag the server still refuses (kept client-valid to
    // reach the server): pin the coded error mapping.
    let err = client(&server)
        .update_me(
            "o1",
            "a1",
            "users",
            &UpdateMeRequest {
                locale: Some("xy".to_string()),
            },
        )
        .await
        .unwrap_err();
    assert_eq!(err.api_status(), Some(422));
    assert_eq!(err.api_code(), Some("invalid_locale"));
}
