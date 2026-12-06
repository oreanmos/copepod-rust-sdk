//! multi-app-platform S4 review round 1: `AppBillingSettingsUpdate` sends only the keys set, and
//! `effective_origins` rides on the `update_allowed_origins` response.

use copepod_sdk::{AppBillingSettingsUpdate, CopepodClient};
use serde_json::{json, Value};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const SETTINGS_PATH: &str = "/api/platform/orgs/org1/apps/app1/billing/settings";

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("admin-bearer")
        .auto_refresh(false)
        .build()
        .unwrap()
}

#[test]
fn default_update_serializes_as_empty_object() {
    let v = serde_json::to_value(AppBillingSettingsUpdate::default()).unwrap();
    assert_eq!(v, json!({}));
}

#[test]
fn one_field_update_sends_only_that_key() {
    let body = AppBillingSettingsUpdate {
        statement_name: Some("Shop".into()),
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_value(&body).unwrap(),
        json!({"statement_name": "Shop"})
    );
}

#[tokio::test]
async fn put_with_update_type_matches_exact_body() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path(SETTINGS_PATH))
        .and(body_json(json!({
            "trial_grace_days": 5,
            "mollie_profile_id": "pfl_x"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "trial_grace_days": 5, "mollie_profile_id": "pfl_x"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let body = AppBillingSettingsUpdate {
        trial_grace_days: Some(5),
        mollie_profile_id: Some("pfl_x".into()),
        ..Default::default()
    };
    let saved = client(&server)
        .update_app_billing_settings("org1", "app1", &body)
        .await
        .unwrap();
    assert_eq!(saved.trial_grace_days, 5);
    assert_eq!(saved.mollie_profile_id.as_deref(), Some("pfl_x"));
}

#[tokio::test]
async fn update_allowed_origins_response_carries_effective_origins() {
    let server = MockServer::start().await;
    let app: Value = json!({
        "id": "app1", "name": "Shop", "slug": "shop", "org_id": "org1",
        "settings": {},
        "created": "2026-12-01T00:00:00Z", "updated": "2026-12-01T00:00:00Z",
        "effective_origins": {
            "firewall": ["https://shop.example"],
            "redirect": ["https://shop.example"],
            "link_base": []
        }
    });
    Mock::given(method("PATCH"))
        .and(path("/api/platform/orgs/org1/apps/app1/allowed-origins"))
        .respond_with(ResponseTemplate::new(200).set_body_json(app))
        .mount(&server)
        .await;
    let app = client(&server)
        .update_allowed_origins(
            "org1",
            "app1",
            &json!({"allowed_origins": ["https://shop.example"]}),
        )
        .await
        .unwrap();
    let o = app.effective_origins.expect("effective_origins is read");
    assert_eq!(o.firewall, ["https://shop.example"]);
    assert_eq!(o.redirect, ["https://shop.example"]);
    assert!(o.link_base.is_empty());
}
