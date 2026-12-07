//! Contract of the one-off products routes (multi-app-products, slice S5): the admin catalogue
//! and purchases (platform bearer) and the app user's `me/products*` routes (app-user bearer).
//! Field names and shapes mirror the server's models and handlers
//! (`copepod-models/src/product*.rs`, `copepod-api-billing/src/handlers/product*.rs`,
//! `me_product*.rs`) and its error body `{status, code, error, message, ...details}`.

use copepod_sdk::{
    AdminProductPurchaseList, CopepodClient, CopepodError, MyProduct, Product, ProductCreate,
    ProductGrant, ProductPurchase, ProductPurchaseFilter, ProductPurchaseRequest, ProductUpdate,
    ALREADY_OWNED_CODE, BILLING_COUNTRY_NOT_SUPPORTED_CODE, FEATURE_IN_USE_CODE,
    GRANT_MANAGED_BY_PURCHASE_CODE, IDEMPOTENCY_KEY_REUSED_CODE, INVALID_CURSOR_CODE,
    INVALID_LIMIT_CODE, INVALID_STATUS_CODE, PRODUCTS_UPGRADING_CODE, PRODUCT_HAS_PURCHASES_CODE,
    PRODUCT_INVALID_CODE, PRODUCT_KEY_TAKEN_CODE, PRODUCT_NOT_FOUND_CODE, PURCHASE_NOT_FOUND_CODE,
    PURCHASE_NOT_REFUNDABLE_CODE, REDIRECT_URL_NOT_ALLOWED_CODE, REFUND_FAILED_CODE,
};
use serde_json::{json, Value};
use wiremock::matchers::{body_json, header, method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

const APP: &str = "/api/platform/orgs/org/apps/app";
const ME: &str = "/api/platform/orgs/org/apps/app/auth/users/me";

/// A client holding the org admin's platform bearer. The API key must never be sent with it.
fn admin(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("platform-bearer")
        .api_key("must-not-send")
        .auto_refresh(false)
        .build()
        .unwrap()
}

/// A client holding an app user's bearer token.
fn user(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("user-bearer")
        .api_key("must-not-send")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn product_json(id: &str, key: &str, active: bool) -> Value {
    json!({
        "id": id, "key": key, "name": "Gold", "description": "All the things",
        "price_minor": 499, "currency": "GBP",
        "grants": [{"feature_key": "premium", "value": "true"}],
        "active": active,
        "created": "2026-12-01T10:00:00Z", "updated": "2026-12-02T10:00:00Z"
    })
}

fn purchase_json(id: &str, status: &str) -> Value {
    json!({
        "id": id, "product_id": "prod-1", "product_key": "gold", "name": "Gold",
        "price_minor": 499, "currency": "GBP", "status": status,
        "checkout_url": "https://pay.example/c", "paid_at": null, "refunded_at": null,
        "created": "2026-12-03T10:00:00Z"
    })
}

fn admin_purchase_json(id: &str, status: &str) -> Value {
    let mut item = purchase_json(id, status);
    let fields = item.as_object_mut().unwrap();
    fields.insert("user_id".into(), json!("user-1"));
    fields.insert("user_erased".into(), json!(false));
    fields.insert("refundable".into(), json!(status == "paid"));
    item
}

/// The server's error body (`ApiError::coded`).
fn error_body(status: u16, code: &str, message: &str) -> Value {
    json!({"status": status, "code": code, "error": code, "message": message})
}

fn grants() -> Vec<ProductGrant> {
    vec![ProductGrant {
        feature_key: "premium".into(),
        value: "true".into(),
    }]
}

fn purchase_request() -> ProductPurchaseRequest {
    ProductPurchaseRequest {
        redirect_url: " https://app.example/back ".into(),
        billing_country: Some(" GB ".into()),
    }
}

async fn no_request_was_made(server: &MockServer) {
    assert!(
        server.received_requests().await.unwrap().is_empty(),
        "an invalid argument must fail before any request"
    );
}

/// Every error helper that reports true for `error`, so a test can say exactly one does.
fn true_helpers(error: &CopepodError) -> Vec<&'static str> {
    let checks: [(&'static str, bool); 16] = [
        ("already_owned", error.is_already_owned()),
        ("product_not_found", error.is_product_not_found()),
        ("product_key_taken", error.is_product_key_taken()),
        ("product_has_purchases", error.is_product_has_purchases()),
        (
            "purchase_not_refundable",
            error.is_purchase_not_refundable(),
        ),
        ("refund_failed", error.is_refund_failed()),
        ("idempotency_key_reused", error.is_idempotency_key_reused()),
        ("feature_in_use", error.is_feature_in_use()),
        (
            "grant_managed_by_purchase",
            error.is_grant_managed_by_purchase(),
        ),
        ("products_upgrading", error.is_products_upgrading()),
        ("purchase_not_found", error.is_purchase_not_found()),
        (
            "billing_country_not_supported",
            error.is_billing_country_not_supported(),
        ),
        (
            "redirect_url_not_allowed",
            error.is_redirect_url_not_allowed(),
        ),
        ("invalid_status", error.is_invalid_status()),
        ("invalid_cursor", error.is_invalid_cursor()),
        ("invalid_limit", error.is_invalid_limit()),
    ];
    checks
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(name, _)| name)
        .collect()
}

/// The error keeps the server's status and code, and exactly the helper of that code says yes.
fn assert_coded(error: &CopepodError, status: u16, code: &str) {
    assert!(
        matches!(
            error,
            CopepodError::Api { .. } | CopepodError::ApiWithDetails { .. }
        ),
        "unexpected {error:?}"
    );
    assert_eq!(error.api_status(), Some(status), "{error:?}");
    assert_eq!(error.api_code(), Some(code), "{error:?}");
    assert_eq!(true_helpers(error), vec![code], "{error:?}");
}

// ---------------------------------------------------------------- error codes

#[test]
fn product_error_code_constants_are_the_servers_codes() {
    for (constant, code) in [
        (ALREADY_OWNED_CODE, "already_owned"),
        (PRODUCT_NOT_FOUND_CODE, "product_not_found"),
        (PRODUCT_KEY_TAKEN_CODE, "product_key_taken"),
        (PRODUCT_HAS_PURCHASES_CODE, "product_has_purchases"),
        (PURCHASE_NOT_REFUNDABLE_CODE, "purchase_not_refundable"),
        (REFUND_FAILED_CODE, "refund_failed"),
        (IDEMPOTENCY_KEY_REUSED_CODE, "idempotency_key_reused"),
        (FEATURE_IN_USE_CODE, "feature_in_use"),
        (GRANT_MANAGED_BY_PURCHASE_CODE, "grant_managed_by_purchase"),
        (PRODUCT_INVALID_CODE, "product_invalid"),
        (PRODUCTS_UPGRADING_CODE, "products_upgrading"),
        (PURCHASE_NOT_FOUND_CODE, "purchase_not_found"),
        (
            BILLING_COUNTRY_NOT_SUPPORTED_CODE,
            "billing_country_not_supported",
        ),
        (REDIRECT_URL_NOT_ALLOWED_CODE, "redirect_url_not_allowed"),
        (INVALID_STATUS_CODE, "invalid_status"),
        (INVALID_CURSOR_CODE, "invalid_cursor"),
        (INVALID_LIMIT_CODE, "invalid_limit"),
    ] {
        assert_eq!(constant, code);
    }
}

#[test]
fn error_helpers_match_their_own_code_only() {
    let api = |status: u16, code: &str| CopepodError::Api {
        status,
        code: Some(code.to_string()),
        message: "no".into(),
    };
    for (status, code) in [
        (409, "already_owned"),
        (404, "product_not_found"),
        (409, "product_key_taken"),
        (409, "product_has_purchases"),
        (409, "purchase_not_refundable"),
        (502, "refund_failed"),
        (409, "idempotency_key_reused"),
        (409, "feature_in_use"),
        (409, "grant_managed_by_purchase"),
        (503, "products_upgrading"),
        (404, "purchase_not_found"),
        (422, "billing_country_not_supported"),
        (422, "redirect_url_not_allowed"),
        (400, "invalid_status"),
        (400, "invalid_cursor"),
        (400, "invalid_limit"),
    ] {
        assert_eq!(true_helpers(&api(status, code)), vec![code]);
    }
    // An unrelated code, a code-less error and a non-API error say no to every helper.
    assert!(true_helpers(&api(409, "capacity_reached")).is_empty());
    let bare = CopepodError::Api {
        status: 409,
        code: None,
        message: "conflict".into(),
    };
    assert!(true_helpers(&bare).is_empty());
    assert!(true_helpers(&CopepodError::InvalidArgument("x".into())).is_empty());
}

#[test]
fn product_invalid_field_reads_the_field_of_a_422() {
    let invalid = |field: &str| CopepodError::ApiWithDetails {
        status: 422,
        code: Some("product_invalid".into()),
        message: format!("{field}: is not valid"),
        details: json!({"status": 422, "code": "product_invalid", "field": field}),
    };
    assert_eq!(
        invalid("price_minor").product_invalid_field(),
        Some("price_minor")
    );
    assert_eq!(invalid("body").product_invalid_field(), Some("body"));
    let other = CopepodError::Api {
        status: 409,
        code: Some("product_key_taken".into()),
        message: "taken".into(),
    };
    assert_eq!(other.product_invalid_field(), None);
    assert_eq!(CopepodError::Auth("x".into()).product_invalid_field(), None);
}

// --------------------------------------------------------------------- models

#[test]
fn product_update_serializes_only_the_fields_that_are_set() {
    let name_only = ProductUpdate {
        name: Some("Renamed".into()),
        ..Default::default()
    };
    // An omitted key keeps the stored value: no other key, not even a null.
    assert_eq!(
        serde_json::to_value(&name_only).unwrap(),
        json!({"name": "Renamed"})
    );
    assert_eq!(
        serde_json::to_value(ProductUpdate::default()).unwrap(),
        json!({})
    );
    let everything = ProductUpdate {
        key: Some("gold2".into()),
        name: Some("Gold 2".into()),
        description: Some("Better".into()),
        price_minor: Some(999),
        currency: Some("EUR".into()),
        grants: Some(grants()),
        active: Some(false),
    };
    assert_eq!(
        serde_json::to_value(&everything).unwrap(),
        json!({
            "key": "gold2", "name": "Gold 2", "description": "Better", "price_minor": 999,
            "currency": "EUR", "grants": [{"feature_key": "premium", "value": "true"}],
            "active": false
        })
    );
}

#[test]
fn product_create_omits_unset_optional_fields() {
    let minimal = ProductCreate {
        key: "gold".into(),
        name: "Gold".into(),
        description: None,
        price_minor: 499,
        currency: "GBP".into(),
        grants: grants(),
        active: None,
    };
    assert_eq!(
        serde_json::to_value(&minimal).unwrap(),
        json!({
            "key": "gold", "name": "Gold", "price_minor": 499, "currency": "GBP",
            "grants": [{"feature_key": "premium", "value": "true"}]
        })
    );
}

#[test]
fn product_decodes_with_optional_fields_missing() {
    // An older server may not send the description.
    let mut older = product_json("prod-1", "gold", true);
    older.as_object_mut().unwrap().remove("description");
    let product: Product = serde_json::from_value(older).unwrap();
    assert_eq!(product.description, "");
    assert_eq!(product.grants, grants());
    assert!(product.active);
    purchase_decodes_without_its_optional_fields();
}

#[test]
fn my_product_flattens_the_product_next_to_owned() {
    let mut item = product_json("prod-1", "gold", false);
    item.as_object_mut()
        .unwrap()
        .insert("owned".into(), json!(true));
    let mine: MyProduct = serde_json::from_value(item).unwrap();
    assert_eq!(mine.product.key, "gold");
    assert_eq!(mine.product.price_minor, 499);
    assert!(!mine.product.active);
    assert!(mine.owned);
}

/// Not a test of its own: a plain `Option` field already decodes when missing, so this alone
/// would pass before the implementation. It runs inside `product_decodes_with_optional_fields_missing`
/// so it keeps guarding the same thing (no required field, no closed status enum) once green.
fn purchase_decodes_without_its_optional_fields() {
    let mut bare = purchase_json("pp-1", "failed");
    let fields = bare.as_object_mut().unwrap();
    for key in ["checkout_url", "paid_at", "refunded_at"] {
        fields.remove(key);
    }
    let purchase: ProductPurchase = serde_json::from_value(bare).unwrap();
    assert_eq!(purchase.status, "failed");
    assert_eq!(purchase.checkout_url, None);
    assert_eq!(purchase.paid_at, None);
    assert_eq!(purchase.refunded_at, None);
    // A status this SDK has not heard of still decodes.
    let mut future = purchase_json("pp-2", "disputed_later");
    future
        .as_object_mut()
        .unwrap()
        .insert("paid_at".into(), json!("2026-12-04T10:00:00Z"));
    let purchase: ProductPurchase = serde_json::from_value(future).unwrap();
    assert_eq!(purchase.status, "disputed_later");
    assert_eq!(purchase.paid_at.as_deref(), Some("2026-12-04T10:00:00Z"));
}

#[test]
fn admin_purchase_list_flattens_items_and_defaults_next_cursor() {
    let page = json!({
        "items": [admin_purchase_json("pp-1", "paid")],
        "total": 1, "limit": 50
    });
    let list: AdminProductPurchaseList = serde_json::from_value(page).unwrap();
    assert_eq!(list.next_cursor, None);
    let item = &list.items[0];
    assert_eq!(item.purchase.id, "pp-1");
    assert_eq!(item.purchase.product_key, "gold");
    assert_eq!(item.user_id, "user-1");
    assert!(!item.user_erased);
    assert!(item.refundable);
}

// ------------------------------------------------------------ admin catalogue

#[tokio::test]
async fn list_products_gets_the_catalogue_with_the_platform_bearer() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{APP}/products")))
        .and(header("authorization", "Bearer platform-bearer"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            product_json("prod-1", "gold", true),
            product_json("prod-2", "silver", false)
        ])))
        .expect(1)
        .mount(&server)
        .await;
    let products = admin(&server).list_products("org", "app").await.unwrap();
    assert_eq!(products.len(), 2);
    assert_eq!(products[0].key, "gold");
    assert_eq!(products[0].grants, grants());
    assert!(!products[1].active);
    let request = &server.received_requests().await.unwrap()[0];
    assert!(request.headers.get("x-api-key").is_none());
}

#[tokio::test]
async fn create_product_posts_the_exact_body_and_decodes_the_201() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{APP}/products")))
        .and(header("authorization", "Bearer platform-bearer"))
        .and(body_json(json!({
            "key": "gold", "name": "Gold", "description": "All the things",
            "price_minor": 499, "currency": "GBP",
            "grants": [{"feature_key": "premium", "value": "true"}],
            "active": false
        })))
        .respond_with(
            ResponseTemplate::new(201).set_body_json(product_json("prod-1", "gold", false)),
        )
        .expect(1)
        .mount(&server)
        .await;
    let created = admin(&server)
        .create_product(
            "org",
            "app",
            &ProductCreate {
                key: "gold".into(),
                name: "Gold".into(),
                description: Some("All the things".into()),
                price_minor: 499,
                currency: "GBP".into(),
                grants: grants(),
                active: Some(false),
            },
        )
        .await
        .unwrap();
    assert_eq!(created.id, "prod-1");
    assert_eq!(created.price_minor, 499);
    assert!(!created.active);
    let request = &server.received_requests().await.unwrap()[0];
    assert!(request.headers.get("x-api-key").is_none());
}

#[tokio::test]
async fn create_product_without_optionals_sends_neither_description_nor_active() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{APP}/products")))
        .and(body_json(json!({
            "key": "gold", "name": "Gold", "price_minor": 499, "currency": "GBP",
            "grants": [{"feature_key": "premium", "value": "true"}]
        })))
        .respond_with(
            ResponseTemplate::new(201).set_body_json(product_json("prod-1", "gold", true)),
        )
        .expect(1)
        .mount(&server)
        .await;
    let created = admin(&server)
        .create_product(
            "org",
            "app",
            &ProductCreate {
                key: "gold".into(),
                name: "Gold".into(),
                description: None,
                price_minor: 499,
                currency: "GBP".into(),
                grants: grants(),
                active: None,
            },
        )
        .await
        .unwrap();
    assert!(created.active);
}

#[tokio::test]
async fn update_product_patches_only_the_set_fields() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path(format!("{APP}/products/prod-1")))
        .and(header("authorization", "Bearer platform-bearer"))
        // `body_json` is an exact match: the other six keys must be absent, not null.
        .and(body_json(json!({"name": "Renamed"})))
        .respond_with(ResponseTemplate::new(200).set_body_json({
            let mut product = product_json("prod-1", "gold", true);
            product["name"] = json!("Renamed");
            product
        }))
        .expect(1)
        .mount(&server)
        .await;
    let updated = admin(&server)
        .update_product(
            "org",
            "app",
            "prod-1",
            &ProductUpdate {
                name: Some("Renamed".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(updated.name, "Renamed");
    let request = &server.received_requests().await.unwrap()[0];
    assert!(request.headers.get("x-api-key").is_none());
}

#[tokio::test]
async fn update_product_can_set_price_and_deactivate() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path(format!("{APP}/products/prod-1")))
        .and(body_json(json!({"price_minor": 799, "active": false})))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(product_json("prod-1", "gold", false)),
        )
        .expect(1)
        .mount(&server)
        .await;
    let updated = admin(&server)
        .update_product(
            "org",
            "app",
            "prod-1",
            &ProductUpdate {
                price_minor: Some(799),
                active: Some(false),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert!(!updated.active);
}

#[tokio::test]
async fn delete_product_sends_a_bodyless_delete_and_accepts_204() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path(format!("{APP}/products/prod-1")))
        .and(header("authorization", "Bearer platform-bearer"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    admin(&server)
        .delete_product("org", "app", "prod-1")
        .await
        .unwrap();
    let request = &server.received_requests().await.unwrap()[0];
    assert!(request.body.is_empty());
    assert!(request.headers.get("x-api-key").is_none());
}

#[tokio::test]
async fn catalogue_writes_validate_the_product_id_before_any_request() {
    let server = MockServer::start().await;
    let c = admin(&server);
    let update = ProductUpdate::default();
    for id in ["", "  ", "a/b", "a?b", "a#b"] {
        assert!(
            matches!(
                c.update_product("org", "app", id, &update).await,
                Err(CopepodError::InvalidArgument(_))
            ),
            "update {id:?}"
        );
        assert!(
            matches!(
                c.delete_product("org", "app", id).await,
                Err(CopepodError::InvalidArgument(_))
            ),
            "delete {id:?}"
        );
    }
    no_request_was_made(&server).await;
}

#[tokio::test]
async fn catalogue_errors_keep_the_servers_status_and_code() {
    // (call, status, code): the server answers each as `ApiError::coded`.
    let cases: [(&str, u16, &str); 8] = [
        ("create", 409, "product_key_taken"),
        ("create", 503, "products_upgrading"),
        ("update", 409, "product_has_purchases"),
        ("update", 404, "product_not_found"),
        ("update", 409, "product_key_taken"),
        ("delete", 409, "product_has_purchases"),
        ("delete", 404, "product_not_found"),
        ("delete", 503, "products_upgrading"),
    ];
    for (call, status, code) in cases {
        let server = MockServer::start().await;
        Mock::given(wiremock::matchers::any())
            .respond_with(
                ResponseTemplate::new(status).set_body_json(error_body(status, code, "no")),
            )
            .expect(1)
            .mount(&server)
            .await;
        let c = admin(&server);
        let error = match call {
            "create" => c
                .create_product(
                    "org",
                    "app",
                    &ProductCreate {
                        key: "gold".into(),
                        name: "Gold".into(),
                        description: None,
                        price_minor: 499,
                        currency: "GBP".into(),
                        grants: grants(),
                        active: None,
                    },
                )
                .await
                .unwrap_err(),
            "update" => c
                .update_product("org", "app", "prod-1", &ProductUpdate::default())
                .await
                .unwrap_err(),
            _ => c.delete_product("org", "app", "prod-1").await.unwrap_err(),
        };
        assert_coded(&error, status, code);
    }
}

#[tokio::test]
async fn product_invalid_maps_with_the_field_it_names() {
    for (field, message) in [
        (
            "price_minor",
            "price_minor: must be from 50 to 1000000 minor units",
        ),
        ("grants", "grants: must have from 1 to 10 entries"),
        ("body", "body: unknown field `colour`"),
    ] {
        let server = MockServer::start().await;
        let mut body = error_body(422, "product_invalid", message);
        body["field"] = json!(field);
        Mock::given(method("POST"))
            .and(path(format!("{APP}/products")))
            .respond_with(ResponseTemplate::new(422).set_body_json(body))
            .expect(1)
            .mount(&server)
            .await;
        let error = admin(&server)
            .create_product(
                "org",
                "app",
                &ProductCreate {
                    key: "gold".into(),
                    name: "Gold".into(),
                    description: None,
                    price_minor: 1,
                    currency: "GBP".into(),
                    grants: grants(),
                    active: None,
                },
            )
            .await
            .unwrap_err();
        assert_eq!(error.api_status(), Some(422));
        assert_eq!(error.api_code(), Some("product_invalid"));
        assert_eq!(error.product_invalid_field(), Some(field));
        assert!(true_helpers(&error).is_empty());
    }
}

#[tokio::test]
async fn feature_in_use_and_grant_managed_by_purchase_map_on_the_existing_deletes() {
    for (status, code, delete_grant) in [
        (409, "feature_in_use", false),
        (409, "grant_managed_by_purchase", true),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .respond_with(
                ResponseTemplate::new(status).set_body_json(error_body(status, code, "no")),
            )
            .expect(1)
            .mount(&server)
            .await;
        let c = admin(&server);
        let error = if delete_grant {
            c.delete_feature_grant("org", "app", "grant-1")
                .await
                .unwrap_err()
        } else {
            c.delete_feature_definition("org", "app", "premium")
                .await
                .unwrap_err()
        };
        assert_coded(&error, status, code);
    }
}

// ------------------------------------------------------------------- app user

#[tokio::test]
async fn list_my_products_sends_the_user_bearer_and_decodes_owned() {
    let server = MockServer::start().await;
    let mut owned_inactive = product_json("prod-2", "silver", false);
    owned_inactive
        .as_object_mut()
        .unwrap()
        .insert("owned".into(), json!(true));
    let mut for_sale = product_json("prod-1", "gold", true);
    for_sale
        .as_object_mut()
        .unwrap()
        .insert("owned".into(), json!(false));
    Mock::given(method("GET"))
        .and(path(format!("{ME}/products")))
        .and(header("authorization", "Bearer user-bearer"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([for_sale, owned_inactive])))
        .expect(1)
        .mount(&server)
        .await;
    let mine = user(&server)
        .list_my_products("org", "app", "users")
        .await
        .unwrap();
    assert_eq!(mine.len(), 2);
    assert_eq!(mine[0].product.key, "gold");
    assert!(mine[0].product.active);
    assert!(!mine[0].owned);
    assert_eq!(mine[1].product.key, "silver");
    assert!(!mine[1].product.active);
    assert!(mine[1].owned);
    let request = &server.received_requests().await.unwrap()[0];
    assert!(request.headers.get("x-api-key").is_none());
}

#[tokio::test]
async fn purchase_product_sends_key_header_trimmed_body_and_returns_the_checkout() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{ME}/products/gold/purchase")))
        .and(header("authorization", "Bearer user-bearer"))
        .and(header("idempotency-key", "k-1"))
        .and(body_json(
            json!({"redirect_url": "https://app.example/back", "billing_country": "GB"}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(purchase_json("pp-1", "pending")))
        .expect(1)
        .mount(&server)
        .await;
    let purchase = user(&server)
        .purchase_product("org", "app", "users", "gold", "k-1", &purchase_request())
        .await
        .unwrap();
    assert_eq!(purchase.id, "pp-1");
    assert_eq!(purchase.status, "pending");
    assert_eq!(purchase.product_key, "gold");
    assert_eq!(purchase.price_minor, 499);
    assert_eq!(
        purchase.checkout_url.as_deref(),
        Some("https://pay.example/c")
    );
    assert_eq!(purchase.paid_at, None);
    let request = &server.received_requests().await.unwrap()[0];
    assert!(request.headers.get("x-api-key").is_none());
}

#[tokio::test]
async fn purchase_product_omits_a_missing_or_blank_billing_country() {
    for country in [None, Some("  ".to_string())] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(format!("{ME}/products/gold/purchase")))
            .and(header("idempotency-key", "k-1"))
            .and(body_json(
                json!({"redirect_url": "https://app.example/back"}),
            ))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(purchase_json("pp-1", "pending")),
            )
            .expect(1)
            .mount(&server)
            .await;
        user(&server)
            .purchase_product(
                "org",
                "app",
                "users",
                "gold",
                "k-1",
                &ProductPurchaseRequest {
                    redirect_url: "https://app.example/back".into(),
                    billing_country: country,
                },
            )
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn purchase_product_validates_before_any_request() {
    let server = MockServer::start().await;
    let c = user(&server);
    let blank = ProductPurchaseRequest {
        redirect_url: "  ".into(),
        billing_country: None,
    };
    let too_long = "k".repeat(161);
    for (key, idempotency_key, body) in [
        ("gold", "", purchase_request()),
        ("gold", "bad key", purchase_request()),
        ("gold", too_long.as_str(), purchase_request()),
        ("gold", "k-1", blank),
        ("", "k-1", purchase_request()),
        ("a/b", "k-1", purchase_request()),
    ] {
        assert!(
            matches!(
                c.purchase_product("org", "app", "users", key, idempotency_key, &body)
                    .await,
                Err(CopepodError::InvalidArgument(_))
            ),
            "{key:?} {idempotency_key:?}"
        );
    }
    no_request_was_made(&server).await;
}

#[tokio::test]
async fn purchase_product_error_codes_map() {
    for (status, code) in [
        (409, "already_owned"),
        (404, "product_not_found"),
        (409, "idempotency_key_reused"),
        (422, "redirect_url_not_allowed"),
        (422, "billing_country_not_supported"),
        (503, "products_upgrading"),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(status).set_body_json(error_body(status, code, "no")),
            )
            .expect(1)
            .mount(&server)
            .await;
        let error = user(&server)
            .purchase_product("org", "app", "users", "gold", "k-1", &purchase_request())
            .await
            .unwrap_err();
        assert_coded(&error, status, code);
    }
}

#[tokio::test]
async fn my_product_purchases_pages_with_limit_and_offset() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{ME}/product-purchases")))
        .and(header("authorization", "Bearer user-bearer"))
        .and(query_param("limit", "10"))
        .and(query_param("offset", "20"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [purchase_json("pp-1", "paid"), purchase_json("pp-2", "refunded")],
            "total": 22, "limit": 10, "offset": 20
        })))
        .expect(1)
        .mount(&server)
        .await;
    let page = user(&server)
        .my_product_purchases("org", "app", "users", Some(10), Some(20))
        .await
        .unwrap();
    assert_eq!(page.items.len(), 2);
    assert_eq!(page.items[1].status, "refunded");
    assert_eq!((page.total, page.limit, page.offset), (22, 10, 20));
}

#[tokio::test]
async fn my_product_purchases_without_paging_sends_no_query() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{ME}/product-purchases")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [], "total": 0, "limit": 50, "offset": 0
        })))
        .expect(1)
        .mount(&server)
        .await;
    let page = user(&server)
        .my_product_purchases("org", "app", "users", None, None)
        .await
        .unwrap();
    assert!(page.items.is_empty());
    assert_eq!((page.total, page.limit, page.offset), (0, 50, 0));
    let request = &server.received_requests().await.unwrap()[0];
    assert_eq!(request.url.query(), None);
}

#[tokio::test]
async fn my_product_purchase_gets_one_and_maps_a_404() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{ME}/product-purchases/pp-1")))
        .and(header("authorization", "Bearer user-bearer"))
        .respond_with(ResponseTemplate::new(200).set_body_json(purchase_json("pp-1", "paid")))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("{ME}/product-purchases/someone-elses")))
        .respond_with(ResponseTemplate::new(404).set_body_json(
            json!({"status": 404, "error": "not_found", "message": "purchase not found"}),
        ))
        .expect(1)
        .mount(&server)
        .await;
    let c = user(&server);
    let purchase = c
        .my_product_purchase("org", "app", "users", "pp-1")
        .await
        .unwrap();
    assert_eq!(purchase.id, "pp-1");
    assert_eq!(purchase.status, "paid");
    let error = c
        .my_product_purchase("org", "app", "users", "someone-elses")
        .await
        .unwrap_err();
    assert_eq!(error.api_status(), Some(404));
}

#[tokio::test]
async fn my_product_purchase_validates_the_id_before_any_request() {
    let server = MockServer::start().await;
    for id in ["", "  ", "a/b", "a?b"] {
        assert!(
            matches!(
                user(&server)
                    .my_product_purchase("org", "app", "users", id)
                    .await,
                Err(CopepodError::InvalidArgument(_))
            ),
            "{id:?}"
        );
    }
    no_request_was_made(&server).await;
}

// ------------------------------------------------------------ admin purchases

#[tokio::test]
async fn list_product_purchases_sends_every_filter_and_decodes_the_page() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{APP}/product-purchases")))
        .and(header("authorization", "Bearer platform-bearer"))
        .and(query_param("user_id", "user-1"))
        .and(query_param("product_id", "prod-1"))
        .and(query_param("status", "paid"))
        .and(query_param("limit", "2"))
        .and(query_param("cursor", "c0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [admin_purchase_json("pp-1", "paid")],
            "total": 5, "limit": 2, "next_cursor": "c1"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let page = admin(&server)
        .list_product_purchases(
            "org",
            "app",
            &ProductPurchaseFilter {
                user_id: Some("user-1".into()),
                product_id: Some("prod-1".into()),
                status: Some("paid".into()),
                limit: Some(2),
                cursor: Some("c0".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!((page.total, page.limit), (5, 2));
    assert_eq!(page.next_cursor.as_deref(), Some("c1"));
    let item = &page.items[0];
    assert_eq!(item.purchase.id, "pp-1");
    assert_eq!(item.user_id, "user-1");
    assert!(!item.user_erased);
    assert!(item.refundable);
    let request = &server.received_requests().await.unwrap()[0];
    assert!(request.headers.get("x-api-key").is_none());
}

#[tokio::test]
async fn list_product_purchases_without_filters_sends_no_query() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{APP}/product-purchases")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [], "total": 0, "limit": 50, "next_cursor": null
        })))
        .expect(1)
        .mount(&server)
        .await;
    let page = admin(&server)
        .list_product_purchases("org", "app", &ProductPurchaseFilter::default())
        .await
        .unwrap();
    assert!(page.items.is_empty());
    assert_eq!(page.next_cursor, None);
    let request = &server.received_requests().await.unwrap()[0];
    assert_eq!(request.url.query(), None);
}

#[tokio::test]
async fn list_product_purchases_follows_next_cursor_to_the_end() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{APP}/product-purchases")))
        .and(query_param("status", "paid"))
        .and(query_param("limit", "2"))
        .and(query_param_is_missing("cursor"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [admin_purchase_json("pp-1", "paid"), admin_purchase_json("pp-2", "paid")],
            "total": 3, "limit": 2, "next_cursor": "opaque-1"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("{APP}/product-purchases")))
        .and(query_param("status", "paid"))
        .and(query_param("limit", "2"))
        .and(query_param("cursor", "opaque-1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [admin_purchase_json("pp-3", "paid")],
            "total": 3, "limit": 2, "next_cursor": null
        })))
        .expect(1)
        .mount(&server)
        .await;
    let c = admin(&server);
    let mut filter = ProductPurchaseFilter {
        status: Some("paid".into()),
        limit: Some(2),
        ..Default::default()
    };
    let mut ids = Vec::new();
    for _ in 0..5 {
        let page = c
            .list_product_purchases("org", "app", &filter)
            .await
            .unwrap();
        ids.extend(page.items.iter().map(|item| item.purchase.id.clone()));
        match page.next_cursor {
            Some(cursor) => filter.cursor = Some(cursor),
            None => break,
        }
    }
    assert_eq!(ids, ["pp-1", "pp-2", "pp-3"]);
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn list_product_purchases_query_errors_map() {
    for (code, message) in [
        ("invalid_status", "status must be one of pending, paid"),
        ("invalid_cursor", "cursor is not valid"),
        (
            "invalid_limit",
            "limit must be a whole number from 1 to 100",
        ),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(400).set_body_json(error_body(400, code, message)))
            .expect(1)
            .mount(&server)
            .await;
        let error = admin(&server)
            .list_product_purchases(
                "org",
                "app",
                &ProductPurchaseFilter {
                    status: Some("bogus".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err();
        assert_coded(&error, 400, code);
    }
}

#[tokio::test]
async fn refund_product_purchase_posts_with_no_body_and_decodes_the_admin_purchase() {
    let server = MockServer::start().await;
    let mut refunded = admin_purchase_json("pp-1", "refunded");
    refunded["refunded_at"] = json!("2026-12-05T10:00:00Z");
    Mock::given(method("POST"))
        .and(path(format!("{APP}/product-purchases/pp-1/refund")))
        .and(header("authorization", "Bearer platform-bearer"))
        .respond_with(ResponseTemplate::new(200).set_body_json(refunded))
        .expect(1)
        .mount(&server)
        .await;
    let item = admin(&server)
        .refund_product_purchase("org", "app", "pp-1")
        .await
        .unwrap();
    assert_eq!(item.purchase.status, "refunded");
    assert_eq!(
        item.purchase.refunded_at.as_deref(),
        Some("2026-12-05T10:00:00Z")
    );
    assert_eq!(item.user_id, "user-1");
    assert!(!item.refundable);
    let request = &server.received_requests().await.unwrap()[0];
    assert!(
        request.body.is_empty(),
        "a refund is always the full price: no body"
    );
    assert!(request.headers.get("x-api-key").is_none());
}

#[tokio::test]
async fn refund_product_purchase_error_codes_map() {
    for (status, code) in [
        (404, "purchase_not_found"),
        (409, "purchase_not_refundable"),
        (502, "refund_failed"),
        (503, "products_upgrading"),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(status).set_body_json(error_body(status, code, "no")),
            )
            .expect(1)
            .mount(&server)
            .await;
        let error = admin(&server)
            .refund_product_purchase("org", "app", "pp-1")
            .await
            .unwrap_err();
        assert_coded(&error, status, code);
    }
}

#[tokio::test]
async fn refund_product_purchase_validates_the_id_before_any_request() {
    let server = MockServer::start().await;
    for id in ["", "  ", "a/b", "a?b", "a#b"] {
        assert!(
            matches!(
                admin(&server)
                    .refund_product_purchase("org", "app", id)
                    .await,
                Err(CopepodError::InvalidArgument(_))
            ),
            "{id:?}"
        );
    }
    no_request_was_made(&server).await;
}
