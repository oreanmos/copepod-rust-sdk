//! google-play-subscriptions S5: the app-user Google Play routes, the summary's `provider` and
//! `manage_url`, the app billing setting `google_play` and the coded errors.

use copepod_sdk::{
    AppBillingSettings, AppBillingSettingsUpdate, CopepodClient, CopepodError,
    GooglePlayAppSettings, GooglePlayProduct, MeBillingSummary, MeGooglePlayPurchaseRequest,
};
use serde_json::{json, Value};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ME: &str = "/api/platform/orgs/org/apps/app/auth/users/me/billing";
const SECRET: &str = "secret-purchase-token";

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("user-bearer")
        .api_key("must-not-send")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn summary(extra: Value) -> Value {
    let mut base = json!({
        "status": "active", "plan_slug": "pro", "plan_name": "Pro",
        "billing_interval": "month", "currency": "GBP", "trial_ends_at": null,
        "current_period_start": null, "current_period_end": null,
        "cancel_at_period_end": false, "access_ends_at": null,
        "next_charge": null, "payment_method": null,
        "pending_plan_change": null, "past_due": null, "trial_used": false
    });
    for (key, value) in extra.as_object().unwrap() {
        base[key] = value.clone();
    }
    base
}

async fn answering(verb: &str, route: String, status: u16, body: Value) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method(verb))
        .and(path(route))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .expect(1)
        .mount(&server)
        .await;
    server
}

async fn assert_no_api_key(server: &MockServer) {
    for request in server.received_requests().await.unwrap() {
        assert!(!request.headers.contains_key("x-api-key"));
    }
}

#[tokio::test]
async fn status_uses_bearer_and_parses_the_products() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{ME}/google-play")))
        .and(header("authorization", "Bearer user-bearer"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "available": true, "package_name": "com.example.app",
            "account_id": "0f8c2a51d9e84b7ca2b1c5d6e7f80912",
            "products": [{ "product_id": "sync_basic", "base_plan_id": "monthly",
                           "plan_slug": "basic", "billing_interval": "month" }],
            "replaces_purchase_token": SECRET, "blocked_by": "website",
            "website_access_ends_at": "2027-01-01T00:00:00Z"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let status = client(&server)
        .me_google_play_status("org", "app", "users")
        .await
        .unwrap();
    assert!(status.available);
    assert_eq!(status.package_name.as_deref(), Some("com.example.app"));
    assert_eq!(
        status.account_id.as_deref(),
        Some("0f8c2a51d9e84b7ca2b1c5d6e7f80912")
    );
    assert_eq!(status.products[0].product_id, "sync_basic");
    assert_eq!(status.products[0].base_plan_id, "monthly");
    assert_eq!(status.products[0].plan_slug, "basic");
    assert_eq!(status.products[0].billing_interval, "month");
    assert_eq!(status.replaces_purchase_token.as_deref(), Some(SECRET));
    assert_eq!(status.blocked_by.as_deref(), Some("website"));
    assert_eq!(
        status.website_access_ends_at.as_deref(),
        Some("2027-01-01T00:00:00Z")
    );
    let debug = format!("{status:?}");
    assert!(!debug.contains(SECRET), "{debug}");
    assert!(debug.contains("com.example.app"), "{debug}");
    assert_no_api_key(&server).await;
}

#[tokio::test]
async fn status_parses_the_unavailable_answer() {
    let server = answering(
        "GET",
        format!("{ME}/google-play"),
        200,
        json!({
            "available": false, "package_name": null, "account_id": null, "products": [],
            "replaces_purchase_token": null, "blocked_by": null
        }),
    )
    .await;
    let status = client(&server)
        .me_google_play_status("org", "app", "users")
        .await
        .unwrap();
    assert!(!status.available && status.products.is_empty());
    assert!(status.package_name.is_none() && status.website_access_ends_at.is_none());
    assert!(format!("{status:?}").contains("replaces_purchase_token: None"));
}

#[tokio::test]
async fn link_purchase_posts_the_token_and_reads_the_summary() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{ME}/google-play/purchases")))
        .and(header("authorization", "Bearer user-bearer"))
        .and(body_json(json!({ "purchase_token": SECRET })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "active",
            "summary": summary(json!({
                "provider": "google_play",
                "manage_url": "https://play.google.com/store/account/subscriptions"
            }))
        })))
        .expect(1)
        .mount(&server)
        .await;
    let body = MeGooglePlayPurchaseRequest {
        purchase_token: SECRET.into(),
    };
    assert!(!format!("{body:?}").contains(SECRET));
    let answer = client(&server)
        .me_google_play_link_purchase("org", "app", "users", &body)
        .await
        .unwrap();
    assert_eq!(answer.status, "active");
    assert_eq!(answer.summary.provider.as_deref(), Some("google_play"));
    assert_eq!(
        answer.summary.manage_url.as_deref(),
        Some("https://play.google.com/store/account/subscriptions")
    );
    assert_no_api_key(&server).await;
}

#[tokio::test]
async fn link_purchase_validates_the_token_length_offline() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "pending", "summary": summary(json!({}))
        })))
        .expect(1)
        .mount(&server)
        .await;
    let client = client(&server);
    for token in [String::new(), "a".repeat(1501)] {
        let body = MeGooglePlayPurchaseRequest {
            purchase_token: token,
        };
        let error = client
            .me_google_play_link_purchase("org", "app", "users", &body)
            .await
            .unwrap_err();
        assert!(
            matches!(error, CopepodError::InvalidArgument(_)),
            "{error:?}"
        );
    }
    let body = MeGooglePlayPurchaseRequest {
        purchase_token: "a".repeat(1500),
    };
    let answer = client
        .me_google_play_link_purchase("org", "app", "users", &body)
        .await
        .unwrap();
    assert_eq!(answer.status, "pending");
}

#[tokio::test]
async fn link_purchase_errors_keep_status_and_code_without_the_token() {
    use copepod_sdk::*;
    for (status, code) in [
        (409, PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT_CODE),
        (409, SUBSCRIPTION_ACTIVE_ELSEWHERE_CODE),
        (409, CHARGED_TWICE_CODE),
        (422, PURCHASE_NOT_VALID_CODE),
        (422, GOOGLE_PLAY_NOT_CONFIGURED_CODE),
        (503, GOOGLE_PLAY_UNAVAILABLE_CODE),
        (503, STORE_PURCHASES_UPGRADING_CODE),
    ] {
        let server = answering(
            "POST",
            format!("{ME}/google-play/purchases"),
            status,
            json!({ "status": status, "code": code, "message": "refused" }),
        )
        .await;
        let body = MeGooglePlayPurchaseRequest {
            purchase_token: SECRET.into(),
        };
        let error = client(&server)
            .me_google_play_link_purchase("org", "app", "users", &body)
            .await
            .unwrap_err();
        assert_eq!(error.api_status(), Some(status));
        assert_eq!(error.api_code(), Some(code));
        assert!(!format!("{error} {error:?}").contains(SECRET));
        assert_eq!(
            error.is_google_play_unavailable(),
            code == "google_play_unavailable"
        );
        assert_eq!(
            error.is_store_purchases_upgrading(),
            code == "store_purchases_upgrading"
        );
        assert!(!error.is_managed_by_google_play());
    }
}

#[test]
fn error_codes_are_the_server_strings() {
    use copepod_sdk::*;
    assert_eq!(
        [
            PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT_CODE,
            SUBSCRIPTION_ACTIVE_ELSEWHERE_CODE,
            CHARGED_TWICE_CODE,
            PURCHASE_NOT_VALID_CODE,
            GOOGLE_PLAY_NOT_CONFIGURED_CODE,
            GOOGLE_PLAY_UNAVAILABLE_CODE,
            STORE_PURCHASES_UPGRADING_CODE,
            MANAGED_BY_GOOGLE_PLAY_CODE,
            GOOGLE_PLAY_SETTINGS_INVALID_CODE,
            GOOGLE_PLAY_PACKAGE_TAKEN_CODE,
            GOOGLE_PLAY_SERVICE_ACCOUNT_INVALID_CODE,
        ],
        [
            "purchase_belongs_to_another_account",
            "subscription_active_elsewhere",
            "charged_twice",
            "purchase_not_valid",
            "google_play_not_configured",
            "google_play_unavailable",
            "store_purchases_upgrading",
            "managed_by_google_play",
            "google_play_settings_invalid",
            "google_play_package_taken",
            "google_play_service_account_invalid",
        ]
    );
}

#[tokio::test]
async fn a_website_operation_reports_managed_by_google_play() {
    let server = answering(
        "POST",
        "/api/platform/orgs/org/apps/app/auth/users/me/subscription/checkout".into(),
        409,
        json!({ "code": "managed_by_google_play", "message": "billed through Google Play" }),
    )
    .await;
    let error = client(&server)
        .me_start_checkout("org", "app", "users", "key-1", &Default::default())
        .await
        .unwrap_err();
    assert!(error.is_managed_by_google_play(), "{error:?}");
}

#[test]
fn a_summary_from_an_older_server_has_no_provider() {
    let parsed: MeBillingSummary = serde_json::from_value(summary(json!({}))).unwrap();
    assert!(parsed.provider.is_none() && parsed.manage_url.is_none());
}

fn product() -> GooglePlayProduct {
    GooglePlayProduct {
        product_id: "sync".into(),
        base_plan_id: "monthly".into(),
        plan_slug: "pro".into(),
        billing_interval: "month".into(),
    }
}

#[test]
fn app_billing_settings_read_and_omit_google_play() {
    let absent: AppBillingSettings = serde_json::from_value(json!({})).unwrap();
    assert!(absent.google_play.is_none());
    assert!(serde_json::to_value(&absent)
        .unwrap()
        .get("google_play")
        .is_none());

    let set: AppBillingSettings = serde_json::from_value(json!({
        "google_play": {
            "package_name": "com.example.app",
            "products": [{ "product_id": "sync", "base_plan_id": "monthly",
                           "plan_slug": "pro", "billing_interval": "month" }]
        }
    }))
    .unwrap();
    let google_play = set.google_play.unwrap();
    assert_eq!(google_play.package_name.as_deref(), Some("com.example.app"));
    assert_eq!(google_play.products, vec![product()]);
}

#[test]
fn a_settings_update_leaves_an_unset_package_out() {
    let update = AppBillingSettingsUpdate {
        google_play: Some(GooglePlayAppSettings {
            package_name: None,
            products: vec![product()],
        }),
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_value(update).unwrap(),
        json!({ "google_play": { "products": [{ "product_id": "sync",
            "base_plan_id": "monthly", "plan_slug": "pro", "billing_interval": "month" }] } })
    );
}
