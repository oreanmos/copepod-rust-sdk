//! Review round 1 of the one-off products slice (multi-app-products, S5): path segments that
//! climb out of their route, an empty patch, and the code-less 503 of a refund. The original
//! contract stays in `tests/products.rs`.

use copepod_sdk::{CopepodClient, CopepodError, ProductPurchaseRequest, ProductUpdate};
use serde_json::json;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("bearer")
        .auto_refresh(false)
        .build()
        .unwrap()
}

/// Values the URL parser would turn into another route: the reviewer's proofs and their kin.
const TRAVERSAL: [&str; 14] = [
    r"..\..\b",
    r"..\..\b\product-purchases\p9",
    "..",
    ".",
    "%2e%2e",
    "%2E%2E",
    "a%2fb",
    "a\\b",
    "a b",
    "a\tb",
    "a\nb",
    "a\u{7f}b",
    "../b",
    "",
];

fn request() -> ProductPurchaseRequest {
    ProductPurchaseRequest {
        redirect_url: "https://app.example/back".into(),
        billing_country: None,
    }
}

async fn assert_refused<T: std::fmt::Debug>(result: Result<T, CopepodError>, what: &str) {
    assert!(
        matches!(result, Err(CopepodError::InvalidArgument(_))),
        "{what}: {result:?}"
    );
}

async fn no_request_was_made(server: &MockServer) {
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "an invalid argument must fail before any request"
    );
}

#[tokio::test]
async fn product_and_purchase_ids_cannot_climb_out_of_their_route() {
    let server = MockServer::start().await;
    let c = client(&server);
    let update = ProductUpdate {
        name: Some("x".into()),
        ..Default::default()
    };
    for id in TRAVERSAL {
        assert_refused(c.delete_product("o", "a", id).await, id).await;
        assert_refused(c.update_product("o", "a", id, &update).await, id).await;
        assert_refused(c.refund_product_purchase("o", "a", id).await, id).await;
        assert_refused(c.my_product_purchase("o", "a", "users", id).await, id).await;
    }
    no_request_was_made(&server).await;
}

#[tokio::test]
async fn product_key_must_match_the_servers_key_rule() {
    let server = MockServer::start().await;
    let c = client(&server);
    let too_long = "a".repeat(49);
    let mut bad: Vec<&str> = TRAVERSAL.to_vec();
    bad.extend(["Gold", "a.b", "-a", "a_b", too_long.as_str()]);
    for key in bad {
        assert_refused(
            c.purchase_product("o", "a", "users", key, "k-1", &request())
                .await,
            key,
        )
        .await;
    }
    no_request_was_made(&server).await;
}

#[tokio::test]
async fn a_valid_key_and_id_still_reach_the_server() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({"status": 404})))
        .mount(&server)
        .await;
    let c = client(&server);
    let longest = "a".repeat(48);
    for key in ["gold", "gold-2", "0", longest.as_str()] {
        let result = c
            .purchase_product("o", "a", "users", key, "k-1", &request())
            .await;
        assert!(matches!(result, Err(CopepodError::Api { .. })), "{key}");
    }
    let result = c.my_product_purchase("o", "a", "users", "pp_1-A.b").await;
    assert!(matches!(result, Err(CopepodError::Api { .. })));
    assert_eq!(server.received_requests().await.unwrap().len(), 5);
}

#[tokio::test]
async fn the_collection_of_every_me_route_is_validated() {
    let server = MockServer::start().await;
    let c = client(&server);
    for collection in ["", "..", r"..\x", "a/b", "a b", "%2e%2e", "a?b"] {
        assert_refused(c.list_my_products("o", "a", collection).await, collection).await;
        assert_refused(
            c.purchase_product("o", "a", collection, "gold", "k-1", &request())
                .await,
            collection,
        )
        .await;
        assert_refused(
            c.my_product_purchases("o", "a", collection, None, None)
                .await,
            collection,
        )
        .await;
        assert_refused(
            c.my_product_purchase("o", "a", collection, "pp-1").await,
            collection,
        )
        .await;
    }
    no_request_was_made(&server).await;
}

#[tokio::test]
async fn the_shared_validator_also_protects_credit_and_storage_packs() {
    let server = MockServer::start().await;
    let c = client(&server);
    let credit = copepod_sdk::CreditPackPurchaseRequest {
        redirect_url: "https://app.example/back".into(),
        billing_country: None,
    };
    for id in TRAVERSAL {
        assert_refused(
            c.purchase_credit_pack("o", "a", "users", id, "k-1", &credit)
                .await,
            id,
        )
        .await;
        assert_refused(c.get_credit_purchase("o", "a", "users", id).await, id).await;
        assert_refused(
            c.subscribe_storage_pack("o", "a", "users", id, 1, "k-1")
                .await,
            id,
        )
        .await;
        assert_refused(c.cancel_storage_pack("o", "a", "users", id).await, id).await;
    }
    no_request_was_made(&server).await;
}

#[tokio::test]
async fn an_empty_update_is_refused_before_any_request() {
    let server = MockServer::start().await;
    let result = client(&server)
        .update_product("o", "a", "prod-1", &ProductUpdate::default())
        .await;
    assert_refused(result, "empty update").await;
    no_request_was_made(&server).await;
}

#[tokio::test]
async fn a_refund_503_without_a_code_is_not_products_upgrading() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(503).set_body_json(json!({
            "status": 503,
            "message": "billing operation 'product:pp-1:refund' requires provider reconciliation before it can continue"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let error = client(&server)
        .refund_product_purchase("o", "a", "pp-1")
        .await
        .unwrap_err();
    assert_eq!(error.api_status(), Some(503));
    assert_eq!(error.api_code(), None);
    assert!(!error.is_products_upgrading());
}
