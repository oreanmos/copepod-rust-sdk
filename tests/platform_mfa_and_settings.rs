//! Platform MFA enrolment and the instance settings, on the routes a real server has.

use copepod_sdk::CopepodClient;
use serde_json::{json, Value};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn answering(
    verb: &str,
    route: &str,
    sent: Value,
    body: Value,
) -> (MockServer, CopepodClient) {
    let server = MockServer::start().await;
    Mock::given(method(verb))
        .and(path(format!("/api/platform/{route}")))
        .and(body_json(sent))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .expect(1)
        .mount(&server)
        .await;
    let client = CopepodClient::builder()
        .base_url(server.uri())
        .token("tok")
        .auto_refresh(false)
        .build()
        .unwrap();
    (server, client)
}

#[tokio::test]
#[allow(deprecated)]
async fn mfa_setup_starts_enrolment() {
    let answer = json!({ "qr_svg": "<svg/>", "totp_uri": "otpauth://totp/x", "recovery_codes": ["aaaa-bbbb"] });
    let (_server, c) = answering("POST", "auth/mfa/enroll", json!({}), answer.clone()).await;
    assert_eq!(c.mfa_setup().await.unwrap(), answer);
}

#[tokio::test]
#[allow(deprecated)]
async fn mfa_enable_confirms_enrolment() {
    let (_server, c) = answering(
        "POST",
        "auth/mfa/confirm-enroll",
        json!({ "code": "123456" }),
        json!({ "message": "MFA enabled" }),
    )
    .await;
    c.mfa_enable("123456").await.unwrap();
}

#[tokio::test]
async fn update_platform_settings_patches() {
    let body = json!({ "settings": { "instance_name": "Probe" } });
    let (_server, c) = answering("PATCH", "settings", body.clone(), json!({ "ok": true })).await;
    assert_eq!(c.update_platform_settings(&body).await.unwrap()["ok"], true);
}
