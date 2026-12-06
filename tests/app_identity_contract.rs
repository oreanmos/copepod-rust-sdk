//! multi-app-platform S4: the SDK contract for app-owned payment identity (A1), the app's
//! `effective_origins` (G-21) and the Mollie profile per app (G-18). Wire shapes come from
//! copepod `docs/api-integration-reference.md` (§3.3, §9 billing settings, error table).

use copepod_sdk::{
    AppBillingSettings, CopepodClient, CopepodError, MOLLIE_PROFILE_INVALID_CODE,
    MOLLIE_PROFILE_NEEDS_ORG_TOKEN_CODE, ORIGIN_NOT_ALLOWED_CODE, REDIRECT_URL_REQUIRED_CODE,
    SIGNUP_RETURN_URL_INVALID_CODE, STATEMENT_NAME_INVALID_CODE,
};
use serde_json::{json, Value};
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Match, Mock, MockServer, Request, ResponseTemplate};

const APP_PATH: &str = "/api/platform/orgs/org1/apps/app1";
const SETTINGS_PATH: &str = "/api/platform/orgs/org1/apps/app1/billing/settings";

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("admin-bearer")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn api(status: u16, code: Option<&str>) -> CopepodError {
    CopepodError::Api {
        status,
        code: code.map(String::from),
        message: "m".into(),
    }
}

fn app_json() -> Value {
    json!({
        "id": "app1", "name": "Shop", "slug": "shop", "org_id": "org1",
        "settings": {},
        "created": "2026-12-01T00:00:00Z", "updated": "2026-12-01T00:00:00Z"
    })
}

fn settings_json(extra: Value) -> Value {
    let mut base = json!({
        "registration_requires_billing": false,
        "trial_authorization_amount_cents": 100,
        "trial_grace_days": 3,
        "allowed_billing_countries": [],
        "trial_requires_payment_method": true,
        "trial_plan_slug": null
    });
    base.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    base
}

/// Matches a JSON request body that has none of the given top-level keys.
struct LacksKeys(&'static [&'static str]);

impl Match for LacksKeys {
    fn matches(&self, request: &Request) -> bool {
        match serde_json::from_slice::<Value>(&request.body) {
            Ok(Value::Object(map)) => self.0.iter().all(|k| !map.contains_key(*k)),
            _ => false,
        }
    }
}

// ---- error codes -----------------------------------------------------------------------------

#[test]
fn constants_match_the_wire_codes() {
    assert_eq!(ORIGIN_NOT_ALLOWED_CODE, "origin_not_allowed");
    assert_eq!(REDIRECT_URL_REQUIRED_CODE, "redirect_url_required");
    assert_eq!(STATEMENT_NAME_INVALID_CODE, "statement_name_invalid");
    assert_eq!(SIGNUP_RETURN_URL_INVALID_CODE, "signup_return_url_invalid");
    assert_eq!(MOLLIE_PROFILE_INVALID_CODE, "mollie_profile_invalid");
    assert_eq!(
        MOLLIE_PROFILE_NEEDS_ORG_TOKEN_CODE,
        "mollie_profile_needs_org_token"
    );
}

#[test]
fn app_identity_code_for_each_code_at_its_status() {
    for (status, code) in [
        (403, "origin_not_allowed"),
        (422, "redirect_url_required"),
        (422, "statement_name_invalid"),
        (422, "signup_return_url_invalid"),
        (422, "mollie_profile_invalid"),
        (422, "mollie_profile_needs_org_token"),
    ] {
        assert_eq!(api(status, Some(code)).app_identity_code(), Some(code));
    }
}

#[test]
fn app_identity_code_ignores_other_codes_statuses_and_variants() {
    // The helper is not a constant None: a real code still comes through.
    assert_eq!(
        api(422, Some("mollie_profile_invalid")).app_identity_code(),
        Some("mollie_profile_invalid")
    );
    assert_eq!(
        api(422, Some("redirect_url_not_allowed")).app_identity_code(),
        None
    );
    assert_eq!(api(422, Some("media_too_large")).app_identity_code(), None);
    assert_eq!(api(422, None).app_identity_code(), None);
    // Right code, wrong status.
    assert_eq!(
        api(500, Some("statement_name_invalid")).app_identity_code(),
        None
    );
    assert_eq!(
        api(422, Some("origin_not_allowed")).app_identity_code(),
        None
    );
    assert_eq!(CopepodError::Auth("x".into()).app_identity_code(), None);
}

#[test]
fn is_origin_not_allowed_only_for_403_origin_not_allowed() {
    assert!(api(403, Some("origin_not_allowed")).is_origin_not_allowed());
    assert!(!api(422, Some("origin_not_allowed")).is_origin_not_allowed());
    assert!(!api(403, Some("forbidden")).is_origin_not_allowed());
    assert!(!api(403, None).is_origin_not_allowed());
    assert!(!CopepodError::InvalidArgument("x".into()).is_origin_not_allowed());
}

#[tokio::test]
async fn each_code_is_mapped_from_the_servers_error_body() {
    // Body shape: copepod ApiError::coded (`status`, `code`, `error`, `message`).
    for (status, code) in [
        (403u16, "origin_not_allowed"),
        (422, "redirect_url_required"),
        (422, "statement_name_invalid"),
        (422, "signup_return_url_invalid"),
        (422, "mollie_profile_invalid"),
        (422, "mollie_profile_needs_org_token"),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path(SETTINGS_PATH))
            .respond_with(ResponseTemplate::new(status).set_body_json(json!({
                "status": status, "code": code, "error": code, "message": "refused"
            })))
            .mount(&server)
            .await;
        let settings: AppBillingSettings =
            serde_json::from_value(settings_json(json!({}))).unwrap();

        let err = client(&server)
            .update_app_billing_settings("org1", "app1", &settings)
            .await
            .unwrap_err();

        assert_eq!(err.api_status(), Some(status), "{code}");
        assert_eq!(err.app_identity_code(), Some(code), "{code}: {err:?}");
        assert_eq!(err.is_origin_not_allowed(), code == "origin_not_allowed");
    }
}

#[tokio::test]
async fn origin_not_allowed_on_an_app_read_is_detected() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(APP_PATH))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({
            "status": 403, "code": "origin_not_allowed", "error": "origin_not_allowed",
            "message": "origin https://evil.example is not allowed for this app"
        })))
        .mount(&server)
        .await;

    let err = client(&server).get_app("org1", "app1").await.unwrap_err();

    assert!(err.is_origin_not_allowed(), "{err:?}");
    assert_eq!(err.app_identity_code(), Some(ORIGIN_NOT_ALLOWED_CODE));
}

// ---- effective_origins -----------------------------------------------------------------------

#[tokio::test]
async fn app_read_carries_effective_origins_when_sent_and_none_when_omitted() {
    let mut with = app_json();
    with["effective_origins"] = json!({
        "firewall": ["https://admin.example.com", "https://shop.example"],
        "redirect": ["https://shop.example"],
        "link_base": ["https://shop.example"]
    });
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(APP_PATH))
        .respond_with(ResponseTemplate::new(200).set_body_json(with))
        .mount(&server)
        .await;
    let app = client(&server).get_app("org1", "app1").await.unwrap();
    let origins = app.effective_origins.expect("effective_origins is read");
    assert_eq!(
        origins.firewall,
        ["https://admin.example.com", "https://shop.example"]
    );
    assert_eq!(origins.redirect, ["https://shop.example"]);
    assert_eq!(origins.link_base, ["https://shop.example"]);

    // An older server omits the key: the app still deserializes, with no sets.
    let older = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(APP_PATH))
        .respond_with(ResponseTemplate::new(200).set_body_json(app_json()))
        .mount(&older)
        .await;
    let app = client(&older).get_app("org1", "app1").await.unwrap();
    assert!(app.effective_origins.is_none());
}

#[tokio::test]
async fn a_missing_set_inside_effective_origins_reads_as_empty() {
    let mut body = app_json();
    body["effective_origins"] = json!({ "firewall": ["https://shop.example"] });
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(APP_PATH))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    let origins = client(&server)
        .get_app("org1", "app1")
        .await
        .unwrap()
        .effective_origins
        .expect("effective_origins is read");
    assert_eq!(origins.firewall, ["https://shop.example"]);
    assert!(origins.redirect.is_empty());
    assert!(origins.link_base.is_empty());
}

// ---- billing settings ------------------------------------------------------------------------

#[tokio::test]
async fn billing_settings_get_reads_the_new_fields_and_tolerates_their_absence() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(SETTINGS_PATH))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(settings_json(json!({
                "statement_name": "Couch Shop",
                "signup_return_url": "https://shop.example/register",
                "mollie_profile_id": "pfl_AbC123"
            }))),
        )
        .mount(&server)
        .await;
    let settings = client(&server)
        .get_app_billing_settings("org1", "app1")
        .await
        .unwrap();
    assert_eq!(settings.statement_name.as_deref(), Some("Couch Shop"));
    assert_eq!(
        settings.signup_return_url.as_deref(),
        Some("https://shop.example/register")
    );
    assert_eq!(settings.mollie_profile_id.as_deref(), Some("pfl_AbC123"));

    // Older servers and apps with nothing set: null or absent both read as None.
    for body in [
        settings_json(json!({})),
        settings_json(json!({
            "statement_name": null, "signup_return_url": null, "mollie_profile_id": null
        })),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(SETTINGS_PATH))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
        let settings = client(&server)
            .get_app_billing_settings("org1", "app1")
            .await
            .unwrap();
        assert_eq!(settings.statement_name, None);
        assert_eq!(settings.signup_return_url, None);
        assert_eq!(settings.mollie_profile_id, None);
    }
}

#[tokio::test]
async fn billing_settings_put_sends_the_new_fields_and_returns_them() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path(SETTINGS_PATH))
        .and(header("authorization", "Bearer admin-bearer"))
        .and(body_partial_json(json!({
            "statement_name": "Couch Shop",
            "signup_return_url": "https://shop.example/register",
            "mollie_profile_id": "pfl_AbC123"
        })))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(settings_json(json!({
                "statement_name": "Couch Shop",
                "signup_return_url": "https://shop.example/register",
                "mollie_profile_id": "pfl_AbC123"
            }))),
        )
        .expect(1)
        .mount(&server)
        .await;
    let mut body: AppBillingSettings = serde_json::from_value(settings_json(json!({}))).unwrap();
    body.statement_name = Some("Couch Shop".into());
    body.signup_return_url = Some("https://shop.example/register".into());
    body.mollie_profile_id = Some("pfl_AbC123".into());

    let saved = client(&server)
        .update_app_billing_settings("org1", "app1", &body)
        .await
        .unwrap();

    assert_eq!(saved.statement_name.as_deref(), Some("Couch Shop"));
    assert_eq!(saved.mollie_profile_id.as_deref(), Some("pfl_AbC123"));
}

#[tokio::test]
async fn a_put_with_only_a_statement_name_leaves_the_other_new_keys_off_the_wire() {
    // The server keeps a stored value only when its key is omitted; null clears it.
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path(SETTINGS_PATH))
        .and(body_partial_json(json!({ "statement_name": "Only This" })))
        .and(LacksKeys(&["signup_return_url", "mollie_profile_id"]))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(settings_json(json!({
                "statement_name": "Only This",
                "signup_return_url": "https://shop.example/register",
                "mollie_profile_id": "pfl_AbC123"
            }))),
        )
        .expect(1)
        .mount(&server)
        .await;
    let mut body: AppBillingSettings = serde_json::from_value(settings_json(json!({}))).unwrap();
    body.statement_name = Some("Only This".into());

    let saved = client(&server)
        .update_app_billing_settings("org1", "app1", &body)
        .await
        .unwrap();

    assert_eq!(
        saved.signup_return_url.as_deref(),
        Some("https://shop.example/register")
    );
}

#[test]
fn unset_new_fields_serialize_without_their_keys() {
    let mut settings: AppBillingSettings =
        serde_json::from_value(settings_json(json!({}))).unwrap();
    settings.statement_name = Some("Only This".into());
    let wire = serde_json::to_value(&settings).unwrap();
    let keys = wire.as_object().unwrap();
    assert_eq!(keys["statement_name"], "Only This");
    assert!(!keys.contains_key("signup_return_url"), "{wire}");
    assert!(!keys.contains_key("mollie_profile_id"), "{wire}");

    let none: AppBillingSettings = serde_json::from_value(settings_json(json!({}))).unwrap();
    let wire = serde_json::to_value(&none).unwrap();
    for key in ["statement_name", "signup_return_url", "mollie_profile_id"] {
        assert!(
            !wire.as_object().unwrap().contains_key(key),
            "{key}: {wire}"
        );
    }
}
