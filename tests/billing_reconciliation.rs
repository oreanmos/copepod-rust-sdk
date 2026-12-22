//! Contract of the 503 `billing_reconciliation_required` error (multi-app-products, slice S7):
//! a billing call to the payment provider that ends with an unknown outcome answers
//! `{status, code, error, message}`; the same request can be sent again after checking the
//! provider. Older servers sent the same 503 without a code.

use copepod_sdk::{CopepodClient, CopepodError, BILLING_RECONCILIATION_REQUIRED_CODE};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ORG: &str = "/api/platform/orgs/org";
const REFUND: &str = "/api/platform/orgs/org/apps/app/product-purchases/pp-1/refund";

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("platform-bearer")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn coded(message: &str) -> Value {
    json!({"status":503,"code":"billing_reconciliation_required",
           "error":"billing_reconciliation_required","message":message})
}

fn uncoded(message: &str) -> Value {
    json!({"status":503,"error":"Service Unavailable","message":message})
}

async fn answer(http: &str, route: &str, body: Value) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method(http))
        .and(path(route))
        .respond_with(ResponseTemplate::new(503).set_body_json(body))
        .mount(&server)
        .await;
    server
}

fn assert_reconciliation(err: &CopepodError, message: &str) {
    assert!(err.is_billing_reconciliation_required(), "{err:?}");
    assert_eq!(err.api_status(), Some(503));
    assert_eq!(err.api_code(), Some(BILLING_RECONCILIATION_REQUIRED_CODE));
    assert!(err.to_string().contains(message), "{err}");
}

fn assert_not_reconciliation(err: &CopepodError, message: &str) {
    assert!(!err.is_billing_reconciliation_required(), "{err:?}");
    assert_eq!(err.api_status(), Some(503));
    assert_eq!(err.api_code(), None);
    assert!(err.to_string().contains(message), "{err}");
}

#[tokio::test]
async fn product_refund_coded_503_is_billing_reconciliation_required() {
    let msg = "The refund outcome is unknown; check the payment provider, then retry.";
    let server = answer("POST", REFUND, coded(msg)).await;
    let err = client(&server)
        .refund_product_purchase("org", "app", "pp-1")
        .await
        .unwrap_err();
    assert_reconciliation(&err, msg);
    assert!(!err.is_refund_failed());
    assert!(!err.is_products_upgrading());
}

#[tokio::test]
async fn product_refund_503_without_a_code_is_not_billing_reconciliation_required() {
    let msg = "Billing provider call failed (refund)";
    let server = answer("POST", REFUND, uncoded(msg)).await;
    let err = client(&server)
        .refund_product_purchase("org", "app", "pp-1")
        .await
        .unwrap_err();
    assert_not_reconciliation(&err, msg);
}

#[tokio::test]
async fn checkout_coded_503_is_billing_reconciliation_required() {
    let msg = "The checkout outcome is unknown; check the payment provider, then retry.";
    let server = answer("POST", &format!("{ORG}/billing/checkout"), coded(msg)).await;
    let err = client(&server)
        .create_checkout_idempotent("org", "order-1", &json!({"plan": "pro"}))
        .await
        .unwrap_err();
    assert_reconciliation(&err, msg);
}

#[tokio::test]
async fn checkout_503_without_a_code_is_not_billing_reconciliation_required() {
    let msg = "Billing provider call failed (checkout)";
    let server = answer("POST", &format!("{ORG}/billing/checkout"), uncoded(msg)).await;
    let err = client(&server)
        .create_checkout_idempotent("org", "order-1", &json!({"plan": "pro"}))
        .await
        .unwrap_err();
    assert_not_reconciliation(&err, msg);
}

#[tokio::test]
async fn plan_change_coded_503_is_billing_reconciliation_required() {
    let msg = "The plan change outcome is unknown; check the payment provider, then retry.";
    let server = answer("PUT", &format!("{ORG}/billing/plan"), coded(msg)).await;
    let err = client(&server)
        .update_plan("org", &json!({"plan_slug": "pro"}))
        .await
        .unwrap_err();
    assert_reconciliation(&err, msg);
}

#[tokio::test]
async fn other_503_codes_are_not_billing_reconciliation_required() {
    let server = answer(
        "POST",
        REFUND,
        json!({"status":503,"code":"products_upgrading","message":"later"}),
    )
    .await;
    let err = client(&server)
        .refund_product_purchase("org", "app", "pp-1")
        .await
        .unwrap_err();
    assert!(!err.is_billing_reconciliation_required());
    assert!(err.is_products_upgrading());
}
