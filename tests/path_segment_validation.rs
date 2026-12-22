//! L3 of the multi-app-products range security review (decision D21): every caller-supplied
//! path segment the SDK puts into a URL (`org_id`, `app_id` and every other id) is checked as
//! one plain segment before any request. A hostile value fails with
//! `CopepodError::InvalidArgument` and the server receives nothing. Without the check a value
//! like `..\..\x` is resolved by `Url::join` outside `/apps/{app}` and reaches another route.
//!
//! One test per method family (one per API module). Each probes the org and app positions with
//! every hostile value, plus the other id positions of the family where it has any. All
//! failures of a test are collected so one run lists every unvalidated method.
//!
//! Left out on purpose: free-form keys that legitimately hold more than one segment or any
//! character (cache key, signed-file key, feature key, env-var key, filename), the ids that go
//! in a request body, and methods with no caller id in the path (see the end of the file).

use copepod_sdk::{
    AnalyticsEvent, CopepodClient, CopepodError, ProductCreate, ProductGrant,
    ProductPurchaseFilter, ProductPurchaseRequest, ProductUpdate, RealtimeSubscriptionOptions,
    RevokeInstanceRoleRequest, SetInstanceRoleRequest, SuggestionListOptions,
};
use serde_json::json;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Dot segments, backslash traversal, an extra segment, a percent-encoded dot segment, and a
/// query smuggler.
const BAD: [&str; 5] = ["..", "..\\..\\x", "a/b", "%2e%2e", "a?b"];

/// A server that answers every request 200 `{}`: if a hostile id gets through, a request shows
/// up in `received_requests` and the call does not fail with `InvalidArgument`.
async fn setup() -> (MockServer, CopepodClient) {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&server)
        .await;
    let client = CopepodClient::builder()
        .base_url(server.uri())
        .token("tok")
        .api_key("key")
        .auto_refresh(false)
        .build()
        .unwrap();
    (server, client)
}

/// One hostile value in one position: expect `InvalidArgument`.
macro_rules! probe {
    ($f:ident, $label:expr, |$bad:ident| $call:expr) => {
        for $bad in BAD {
            let r: Result<(), CopepodError> = $call.await.map(|_| ());
            if !matches!(r, Err(CopepodError::InvalidArgument(_))) {
                $f.push(format!("{} with {:?}: got {:?}", $label, $bad, r));
            }
        }
    };
}

/// A hostile value in the org position, then in the app position, the other being normal.
macro_rules! probe_oa {
    ($f:ident, $label:expr, |$o:ident, $a:ident| $call:expr) => {
        for bad in BAD {
            for ($o, $a) in [(bad, "a"), ("o", bad)] {
                let r: Result<(), CopepodError> = $call.await.map(|_| ());
                if !matches!(r, Err(CopepodError::InvalidArgument(_))) {
                    $f.push(format!(
                        "{} with org={:?} app={:?}: got {:?}",
                        $label, $o, $a, r
                    ));
                }
            }
        }
    };
}

/// Fail listing every method that accepted a hostile value or sent a request.
async fn finish(server: &MockServer, mut failures: Vec<String>) {
    for req in server.received_requests().await.unwrap() {
        failures.push(format!(
            "request reached the server: {} {}",
            req.method, req.url
        ));
    }
    assert!(
        failures.is_empty(),
        "{} problem(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

fn grants() -> Vec<ProductGrant> {
    vec![ProductGrant {
        feature_key: "premium".into(),
        value: "true".into(),
    }]
}

// ---------------------------------------------------------------- products (the L3 finding)

#[tokio::test]
async fn products_admin_routes_validate_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    let create = ProductCreate {
        key: "gold".into(),
        name: "Gold".into(),
        description: None,
        price_minor: 499,
        currency: "GBP".into(),
        grants: grants(),
        active: None,
    };
    let filter = ProductPurchaseFilter::default();
    probe_oa!(f, "list_products", |o, a| c.list_products(o, a));
    probe_oa!(f, "create_product", |o, a| c.create_product(o, a, &create));
    probe_oa!(f, "update_product", |o, a| c.update_product(
        o,
        a,
        "p",
        &ProductUpdate::default()
    ));
    probe_oa!(f, "delete_product", |o, a| c.delete_product(o, a, "p"));
    probe_oa!(f, "list_product_purchases", |o, a| c
        .list_product_purchases(o, a, &filter));
    probe_oa!(f, "refund_product_purchase", |o, a| c
        .refund_product_purchase(o, a, "pp"));
    finish(&server, f).await;
}

#[tokio::test]
async fn products_me_routes_validate_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    let buy = ProductPurchaseRequest {
        redirect_url: "https://app.example/back".into(),
        billing_country: None,
    };
    probe_oa!(f, "list_my_products", |o, a| c
        .list_my_products(o, a, "users"));
    probe_oa!(f, "purchase_product", |o, a| c
        .purchase_product(o, a, "users", "gold", "idem-1", &buy));
    probe_oa!(f, "my_product_purchases", |o, a| c
        .my_product_purchases(o, a, "users", None, None));
    probe_oa!(f, "my_product_purchase", |o, a| c
        .my_product_purchase(o, a, "users", "pp"));
    finish(&server, f).await;
}

#[tokio::test]
async fn products_delete_with_backslash_traversal_does_not_leave_the_app() {
    // The review's own example, spelled out: it must not be sent anywhere.
    let (server, c) = setup().await;
    let r = c.delete_product("o", "..\\..\\x", "p").await;
    assert!(
        matches!(r, Err(CopepodError::InvalidArgument(_))),
        "got {r:?}"
    );
    finish(&server, Vec::new()).await;
}

// ---------------------------------------------------------------- credit packs, storage, credits

#[tokio::test]
async fn credit_packs_validate_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_packs", |o, a| c.list_packs(o, a, "users"));
    probe_oa!(f, "list_credit_purchases", |o, a| c
        .list_credit_purchases(o, a, "users", None, None));
    probe_oa!(f, "get_credit_purchase", |o, a| c
        .get_credit_purchase(o, a, "users", "pp"));
    finish(&server, f).await;
}

#[tokio::test]
async fn credits_validate_org_app_and_collection() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "get_current_credits", |o, a| c
        .get_current_credits(o, a, "users"));
    probe!(f, "get_current_credits collection", |bad| c
        .get_current_credits("o", "a", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn storage_packs_validate_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_storage_packs", |o, a| c
        .list_storage_packs(o, a, "users"));
    probe_oa!(f, "cancel_storage_pack", |o, a| c
        .cancel_storage_pack(o, a, "users", "s"));
    finish(&server, f).await;
}

#[tokio::test]
async fn storage_validates_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "me_storage_usage", |o, a| c
        .me_storage_usage(o, a, "users"));
    finish(&server, f).await;
}

// ---------------------------------------------------------------- billing

#[tokio::test]
async fn billing_org_routes_validate_org() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "get_billing_status", |bad| c.get_billing_status(bad));
    probe!(f, "list_plans", |bad| c.list_plans(bad));
    probe!(f, "cancel_subscription", |bad| c.cancel_subscription(bad));
    probe!(f, "list_payments", |bad| c.list_payments(bad));
    probe!(f, "get_usage", |bad| c.get_usage(bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn billing_app_routes_validate_org_app_and_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "get_app_billing_catalog", |o, a| c
        .get_app_billing_catalog(o, a));
    probe_oa!(f, "get_app_billing_settings", |o, a| c
        .get_app_billing_settings(o, a));
    probe_oa!(f, "list_app_discount_campaigns", |o, a| c
        .list_app_discount_campaigns(o, a));
    probe_oa!(f, "delete_app_discount_campaign", |o, a| c
        .delete_app_discount_campaign(o, a, "camp"));
    probe_oa!(f, "get_app_billing_intent", |o, a| c
        .get_app_billing_intent(o, a, "int"));
    probe!(f, "get_app_billing_intent intent_id", |bad| c
        .get_app_billing_intent("o", "a", bad));
    probe_oa!(f, "cancel_current_app_subscription", |o, a| c
        .cancel_current_app_subscription(o, a, "users"));
    probe_oa!(f, "get_current_ai_usage", |o, a| c
        .get_current_ai_usage(o, a, "users"));
    finish(&server, f).await;
}

#[tokio::test]
async fn billing_self_service_validates_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "me_billing_summary", |o, a| c
        .me_billing_summary(o, a, "users"));
    probe_oa!(f, "me_get_receipt_html", |o, a| c
        .me_get_receipt_html(o, a, "users", "r"));
    finish(&server, f).await;
}

#[tokio::test]
async fn entitlements_validate_org_and_override_id() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "get_entitlements", |bad| c.get_entitlements(bad));
    probe!(f, "delete_entitlement_override org", |bad| c
        .delete_entitlement_override(bad, "x"));
    probe!(f, "delete_entitlement_override id", |bad| c
        .delete_entitlement_override("o", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn usage_analytics_validates_org() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "get_usage_analytics", |bad| c.get_usage_analytics(bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn addons_validate_org_app_and_plan() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_app_addons", |o, a| c.list_app_addons(o, a, None));
    probe_oa!(f, "list_subscription_addons", |o, a| c
        .list_subscription_addons(o, a));
    probe!(f, "list_plan_addons", |bad| c.list_plan_addons(bad));
    probe_oa!(f, "add_subscription_addon_idempotent", |o, a| c
        .add_subscription_addon_idempotent(o, a, "k", "key"));
    probe_oa!(f, "cancel_subscription_addon_idempotent", |o, a| c
        .cancel_subscription_addon_idempotent(o, a, "k", "key"));
    probe!(f, "create_checkout_idempotent", |bad| c
        .create_checkout_idempotent(bad, "key", &json!({})));
    let change = serde_json::from_value(json!({ "target_plan": "pro" })).unwrap();
    probe_oa!(f, "change_app_user_plan_idempotent", |o, a| c
        .change_app_user_plan_idempotent(o, a, "users", "key", &change));
    probe!(f, "change_app_user_plan_idempotent collection", |bad| c
        .change_app_user_plan_idempotent("o", "a", bad, "key", &change));
    finish(&server, f).await;
}

#[tokio::test]
async fn plan_features_validate_plan_id() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "list_plan_features", |bad| c.list_plan_features(bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn plans_validate_plan_id() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "delete_plan", |bad| c.delete_plan(bad));
    probe!(f, "update_plan_admin", |bad| c
        .update_plan_admin(bad, &json!({})));
    finish(&server, f).await;
}

// ---------------------------------------------------------------- apps and their config

#[tokio::test]
async fn apps_validate_org_app_and_key_id() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "list_apps", |bad| c.list_apps(bad));
    probe_oa!(f, "get_app", |o, a| c.get_app(o, a));
    probe_oa!(f, "delete_app", |o, a| c.delete_app(o, a));
    probe_oa!(f, "list_api_keys", |o, a| c.list_api_keys(o, a));
    probe_oa!(f, "revoke_api_key", |o, a| c.revoke_api_key(o, a, "k"));
    probe!(f, "revoke_api_key key_id", |bad| c
        .revoke_api_key("o", "a", bad));
    probe_oa!(f, "update_allowed_origins", |o, a| c
        .update_allowed_origins(o, a, &json!({})));
    finish(&server, f).await;
}

#[tokio::test]
async fn app_users_validate_org_app_and_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_app_users", |o, a| c.list_app_users(o, a));
    probe_oa!(f, "get_app_user", |o, a| c.get_app_user(o, a, "u"));
    probe!(f, "get_app_user user_id", |bad| c
        .get_app_user("o", "a", bad));
    probe!(f, "get_user_stats user_id", |bad| c
        .get_user_stats("o", "a", bad));
    probe_oa!(f, "list_achievements", |o, a| c.list_achievements(o, a));
    probe_oa!(f, "delete_achievement", |o, a| c
        .delete_achievement(o, a, "x"));
    probe!(f, "delete_achievement id", |bad| c
        .delete_achievement("o", "a", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn collections_validate_org_app_and_collection_id() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_collections", |o, a| c.list_collections(o, a));
    probe_oa!(f, "get_collection", |o, a| c.get_collection(o, a, "c"));
    probe!(f, "get_collection collection_id", |bad| c
        .get_collection("o", "a", bad));
    probe!(f, "delete_collection collection_id", |bad| c
        .delete_collection("o", "a", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn actions_validate_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "get_action_matrix", |o, a| c.get_action_matrix(o, a));
    finish(&server, f).await;
}

#[tokio::test]
async fn roles_validate_org_app_and_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_roles", |o, a| c.list_roles(o, a));
    probe_oa!(f, "delete_role", |o, a| c.delete_role(o, a, "r"));
    probe!(f, "delete_role role_id", |bad| c.delete_role("o", "a", bad));
    probe_oa!(f, "list_user_roles", |o, a| c.list_user_roles(o, a, "u"));
    probe!(f, "list_user_roles user_id", |bad| c
        .list_user_roles("o", "a", bad));
    probe!(f, "revoke_role role_id", |bad| c
        .revoke_role("o", "a", "u", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn feature_definitions_validate_org_app_and_subject() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_feature_definitions", |o, a| c
        .list_feature_definitions(o, a));
    probe_oa!(f, "resolve_user_features", |o, a| c
        .resolve_user_features(o, a, "u"));
    probe!(f, "resolve_user_features user_id", |bad| c
        .resolve_user_features("o", "a", bad));
    probe!(f, "resolve_features subject_id", |bad| c
        .resolve_features("o", "a", "user", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn feature_grants_validate_org_app_and_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_feature_grants", |o, a| c
        .list_feature_grants(o, a, "user", "u"));
    probe!(f, "list_feature_grants subject_id", |bad| c
        .list_feature_grants("o", "a", "user", bad));
    probe_oa!(f, "delete_feature_grant", |o, a| c
        .delete_feature_grant(o, a, "g"));
    probe!(f, "delete_feature_grant grant_id", |bad| c
        .delete_feature_grant("o", "a", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn cache_validates_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_cache_keys", |o, a| c.list_cache_keys(o, a));
    probe_oa!(f, "get_cache_entry", |o, a| c.get_cache_entry(o, a, "k"));
    probe_oa!(f, "flush_cache", |o, a| c.flush_cache(o, a));
    finish(&server, f).await;
}

#[tokio::test]
async fn settings_validate_org_app_and_template_purpose() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "get_email_sender", |o, a| c.get_email_sender(o, a));
    probe_oa!(f, "delete_email_sender", |o, a| c.delete_email_sender(o, a));
    probe_oa!(f, "list_email_templates", |o, a| c
        .list_email_templates(o, a));
    probe_oa!(f, "get_email_template", |o, a| c.get_email_template(
        o,
        a,
        "verification"
    ));
    probe!(f, "get_email_template purpose", |bad| c
        .get_email_template("o", "a", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn import_backup_validate_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_backups", |o, a| c.list_backups(o, a));
    probe_oa!(f, "get_backup_policy", |o, a| c.get_backup_policy(o, a));
    probe_oa!(f, "get_backup_health", |o, a| c.get_backup_health(o, a));
    probe_oa!(f, "create_backup", |o, a| c.create_backup(o, a, &json!({})));
    finish(&server, f).await;
}

#[tokio::test]
async fn migrations_validate_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_migrations", |o, a| c.list_migrations(o, a));
    probe_oa!(f, "sync_migrations", |o, a| c.sync_migrations(o, a, &[]));
    finish(&server, f).await;
}

// ---------------------------------------------------------------- app auth and users

#[tokio::test]
async fn app_auth_validates_org_app_and_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "app_login", |o, a| c.app_login(
        o,
        a,
        "users",
        "me@x.test",
        "pw"
    ));
    probe_oa!(f, "request_verification", |o, a| c.request_verification(
        o,
        a,
        "users",
        "me@x.test"
    ));
    probe_oa!(f, "request_password_reset", |o, a| c
        .request_password_reset(o, a, "users", "me@x.test"));
    probe_oa!(f, "app_mfa_enroll", |o, a| c.app_mfa_enroll(o, a, "users"));
    probe_oa!(f, "admin_set_password", |o, a| c
        .admin_set_password(o, a, "users", "u", "pw"));
    probe!(f, "admin_set_password user_id", |bad| c
        .admin_set_password("o", "a", "users", bad, "pw"));
    finish(&server, f).await;
}

#[tokio::test]
async fn app_profile_validates_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "app_auth_me", |o, a| c.app_auth_me(o, a, "users"));
    probe_oa!(f, "get_my_profile", |o, a| c.get_my_profile(o, a, "users"));
    probe_oa!(f, "update_my_profile", |o, a| c.update_my_profile(
        o,
        a,
        "users",
        Some("n")
    ));
    finish(&server, f).await;
}

// ---------------------------------------------------------------- records, files, realtime

#[tokio::test]
async fn records_validate_org_app_and_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "records().list", |o, a| c.records(o, a, "posts").list());
    probe_oa!(f, "records().get_one", |o, a| c
        .records(o, a, "posts")
        .get_one("r"));
    probe!(f, "records().get_one record_id", |bad| c
        .records("o", "a", "posts")
        .get_one(bad));
    probe!(f, "records collection", |bad| c
        .records("o", "a", bad)
        .list());
    probe_oa!(f, "create_record", |o, a| c.create_record(
        o,
        a,
        "posts",
        &json!({})
    ));
    probe_oa!(f, "update_record", |o, a| c.update_record(
        o,
        a,
        "posts",
        "r",
        &json!({})
    ));
    probe!(f, "update_record record_id", |bad| c.update_record(
        "o",
        "a",
        "posts",
        bad,
        &json!({})
    ));
    probe_oa!(f, "delete_record", |o, a| c
        .delete_record(o, a, "posts", "r"));
    probe!(f, "delete_record record_id", |bad| c
        .delete_record("o", "a", "posts", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn files_validate_org_app_collection_and_record() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "download_file", |o, a| c
        .download_file(o, a, "posts", "r", "f.png"));
    probe!(f, "download_file collection", |bad| c
        .download_file("o", "a", bad, "r", "f.png"));
    probe!(f, "download_file record_id", |bad| c
        .download_file("o", "a", "posts", bad, "f.png"));
    probe_oa!(f, "delete_file", |o, a| c
        .delete_file(o, a, "posts", "r", "f.png"));
    finish(&server, f).await;
}

#[tokio::test]
async fn realtime_validates_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "subscribe", |o, a| c.subscribe(o, a));
    probe_oa!(f, "subscribe_with_options", |o, a| c
        .subscribe_with_options(
            o,
            a,
            RealtimeSubscriptionOptions::default()
        ));
    finish(&server, f).await;
}

#[tokio::test]
async fn instance_administration_validates_user_id() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "set_instance_role user_id", |bad| c.set_instance_role(
        bad,
        &SetInstanceRoleRequest {
            role: "admin".into(),
            reason: "r".into()
        }
    ));
    probe!(f, "revoke_instance_role user_id", |bad| c
        .revoke_instance_role(
            bad,
            &RevokeInstanceRoleRequest { reason: "r".into() }
        ));
    finish(&server, f).await;
}

// ---------------------------------------------------------------- spaces

#[tokio::test]
async fn spaces_validate_org_app_and_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_spaces", |o, a| c.list_spaces(o, a));
    probe_oa!(f, "get_space", |o, a| c.get_space(o, a, "s"));
    probe!(f, "get_space space_id", |bad| c.get_space("o", "a", bad));
    probe_oa!(f, "delete_space", |o, a| c.delete_space(o, a, "s"));
    probe_oa!(f, "list_space_members", |o, a| c
        .list_space_members(o, a, "s"));
    probe!(f, "remove_space_member user_id", |bad| c
        .remove_space_member("o", "a", "s", bad));
    probe_oa!(f, "list_space_invites", |o, a| c
        .list_space_invites(o, a, "s"));
    probe!(f, "revoke_space_invite invite_id", |bad| c
        .revoke_space_invite("o", "a", "s", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn space_activity_validates_org_app_and_space() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_space_activity", |o, a| c.list_space_activity(
        o,
        a,
        "s",
        None,
        None,
        &[]
    ));
    probe!(f, "list_space_activity space_id", |bad| c
        .list_space_activity("o", "a", bad, None, None, &[]));
    finish(&server, f).await;
}

#[tokio::test]
async fn space_anonymous_validates_org_app_and_space() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "set_space_anonymous_read", |o, a| c
        .set_space_anonymous_read(o, a, "s", true));
    probe_oa!(f, "get_public_commons", |o, a| c
        .get_public_commons(o, a, "s"));
    probe!(f, "get_public_commons space_id", |bad| c
        .get_public_commons("o", "a", bad));
    probe!(f, "get_public_commons_record record_id", |bad| c
        .get_public_commons_record("o", "a", "s", "posts", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn space_commons_validate_org_app_and_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    let opts = SuggestionListOptions::default();
    probe_oa!(f, "list_space_suggestions", |o, a| c
        .list_space_suggestions(o, a, "s", &opts));
    probe!(f, "list_space_suggestions space_id", |bad| c
        .list_space_suggestions("o", "a", bad, &opts));
    probe!(f, "accept_space_suggestion suggestion_id", |bad| c
        .accept_space_suggestion("o", "a", "s", bad, None));
    finish(&server, f).await;
}

#[tokio::test]
async fn space_records_validate_org_app_and_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "create_record_in_space", |o, a| c
        .create_record_in_space(o, a, "posts", "s", &json!({})));
    probe_oa!(f, "delete_record_in_space", |o, a| c
        .delete_record_in_space(o, a, "posts", "s", "r"));
    probe!(f, "delete_record_in_space space_id", |bad| c
        .delete_record_in_space("o", "a", "posts", bad, "r"));
    probe_oa!(f, "download_file_in_space", |o, a| c
        .download_file_in_space(o, a, "posts", "s", "r", "f.png"));
    finish(&server, f).await;
}

#[tokio::test]
async fn space_sharing_validates_org_app_and_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_share_links", |o, a| c.list_share_links(o, a, "s"));
    probe!(f, "list_share_links space_id", |bad| c
        .list_share_links("o", "a", bad));
    probe_oa!(f, "revoke_share_link", |o, a| c
        .revoke_share_link(o, a, "l"));
    probe!(f, "revoke_share_link link_id", |bad| c
        .revoke_share_link("o", "a", bad));
    probe_oa!(f, "shared_link_info", |o, a| c
        .shared_link_info(o, a, "token1"));
    probe_oa!(f, "list_space_comments", |o, a| c
        .list_space_comments(o, a, "s", None, None));
    finish(&server, f).await;
}

// ---------------------------------------------------------------- audience, email, trust, AI

#[tokio::test]
async fn audience_validates_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_active_announcements", |o, a| c
        .list_active_announcements(o, a));
    finish(&server, f).await;
}

#[tokio::test]
async fn owner_audience_validates_org_app_and_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "me_audience", |o, a| c.me_audience(o, a, "users"));
    probe_oa!(f, "me_delete_audience_subscriber", |o, a| c
        .me_delete_audience_subscriber(o, a, "users", "x"));
    probe!(f, "me_delete_audience_subscriber id", |bad| c
        .me_delete_audience_subscriber("o", "a", "users", bad));
    probe_oa!(f, "send_owner_issue", |o, a| c
        .send_owner_issue(o, a, "owner", "i"));
    probe!(f, "send_owner_issue issue_id", |bad| c
        .send_owner_issue("o", "a", "owner", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn email_validates_org_app_and_delivery_id() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "get_email_delivery", |o, a| c
        .get_email_delivery(o, a, "d"));
    probe!(f, "get_email_delivery delivery_id", |bad| c
        .get_email_delivery("o", "a", bad));
    probe_oa!(f, "cancel_email_delivery", |o, a| c
        .cancel_email_delivery(o, a, "d"));
    finish(&server, f).await;
}

#[tokio::test]
async fn trust_validates_org_app_and_collection() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "my_restrictions", |o, a| c
        .my_restrictions(o, a, "users"));
    probe_oa!(f, "list_trust_actions", |o, a| c
        .list_trust_actions(o, a, None, 10));
    finish(&server, f).await;
}

#[tokio::test]
async fn trust_admin_validates_org_app_and_user() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_flagged_app_users", |o, a| c
        .list_flagged_app_users(o, a));
    probe_oa!(f, "get_app_user_trust", |o, a| c
        .get_app_user_trust(o, a, "u"));
    probe!(f, "get_app_user_trust user_id", |bad| c
        .get_app_user_trust("o", "a", bad));
    probe!(f, "unsuspend_app_user user_id", |bad| c
        .unsuspend_app_user("o", "a", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn ai_validates_org_app_and_collection() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "get_ai_models", |o, a| c.get_ai_models(o, a, "users"));
    probe!(f, "get_ai_models collection", |bad| c
        .get_ai_models("o", "a", bad));
    probe_oa!(f, "ai_chat", |o, a| c.ai_chat(
        o,
        a,
        "users",
        &json!({"messages":[]}),
        None
    ));
    probe_oa!(f, "ai_delete_file", |o, a| c
        .ai_delete_file(o, a, "users", "file1"));
    finish(&server, f).await;
}

#[tokio::test]
async fn ai_laya_validates_org_app_and_collection() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "ai_donations_status", |o, a| c
        .ai_donations_status(o, a, "users"));
    probe_oa!(f, "ai_delete_donations", |o, a| c
        .ai_delete_donations(o, a, "users"));
    probe!(f, "ai_donations_status collection", |bad| c
        .ai_donations_status("o", "a", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn analytics_validates_org_and_app() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    let event = AnalyticsEvent {
        name: "custom:ping".into(),
        occurred_at: chrono::Utc::now(),
        user_id: None,
        path: None,
        referrer: None,
        ip: None,
        user_agent: None,
        acquisition: None,
        props: None,
    };
    probe_oa!(f, "track_events", |o, a| c.track_events(
        o,
        a,
        std::slice::from_ref(&event)
    ));
    finish(&server, f).await;
}

// ---------------------------------------------------------------- orgs, support, platform admin

#[tokio::test]
async fn orgs_validate_org_and_member_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "get_org", |bad| c.get_org(bad));
    probe!(f, "delete_org", |bad| c.delete_org(bad));
    probe!(f, "list_org_members", |bad| c.list_org_members(bad));
    probe!(f, "remove_org_member org", |bad| c
        .remove_org_member(bad, "u"));
    probe!(f, "remove_org_member user", |bad| c
        .remove_org_member("o", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn org_invites_validate_org_and_invite_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "list_invites", |bad| c.list_invites(bad));
    probe!(f, "resend_invite org", |bad| c.resend_invite(bad, "i"));
    probe!(f, "resend_invite invite", |bad| c.resend_invite("o", bad));
    probe!(f, "revoke_invite invite", |bad| c.revoke_invite("o", bad));
    probe!(f, "accept_invite token", |bad| c.accept_invite(bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn iam_validates_org_and_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "list_iam_roles", |bad| c.list_iam_roles(bad));
    probe!(f, "get_iam_role org", |bad| c.get_iam_role(bad, "r"));
    probe!(f, "get_iam_role role", |bad| c.get_iam_role("o", bad));
    probe!(f, "delete_policy_binding binding", |bad| c
        .delete_policy_binding("o", bad));
    probe!(f, "delete_service_account sa", |bad| c
        .delete_service_account("o", bad));
    probe!(f, "list_service_accounts", |bad| c
        .list_service_accounts(bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn governance_validates_org_and_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "list_retention_policies", |bad| c
        .list_retention_policies(bad));
    probe!(f, "delete_retention_policy policy", |bad| c
        .delete_retention_policy("o", bad));
    probe!(f, "get_export export", |bad| c.get_export("o", bad));
    probe!(f, "get_dsar_request request", |bad| c
        .get_dsar_request("o", bad));
    probe!(f, "list_exports", |bad| c.list_exports(bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn support_macros_validate_org_and_macro_id() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "list_macros", |bad| c.list_macros(bad));
    probe!(f, "delete_macro org", |bad| c.delete_macro(bad, "m"));
    probe!(f, "delete_macro macro", |bad| c.delete_macro("o", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn tickets_validate_org_app_and_ticket_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "list_app_tickets", |o, a| c.list_app_tickets(o, a));
    probe_oa!(f, "get_app_ticket", |o, a| c.get_app_ticket(o, a, "t"));
    probe!(f, "get_app_ticket ticket_id", |bad| c
        .get_app_ticket("o", "a", bad));
    probe_oa!(f, "list_comments", |o, a| c.list_comments(o, a, "t"));
    probe!(f, "download_attachment attachment_id", |bad| c
        .download_attachment("o", "a", "t", bad));
    probe!(f, "get_ticket", |bad| c.get_ticket(bad));
    probe!(f, "list_support_tickets", |bad| c.list_support_tickets(bad));
    probe!(f, "get_support_ticket_with_comments org", |bad| c
        .get_support_ticket_with_comments(bad, "t"));
    probe!(f, "get_support_ticket_with_comments ticket", |bad| c
        .get_support_ticket_with_comments("o", bad));
    probe!(f, "get_support_ticket org", |bad| c
        .get_support_ticket(bad, "t"));
    probe!(f, "get_support_ticket ticket", |bad| c
        .get_support_ticket("o", bad));
    probe!(f, "assign_support_ticket user_id", |bad| c
        .assign_support_ticket("o", "t", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn buckets_validate_org_and_bucket_id() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "list_buckets", |bad| c.list_buckets(bad));
    probe!(f, "delete_bucket org", |bad| c.delete_bucket(bad, "b"));
    probe!(f, "delete_bucket bucket", |bad| c.delete_bucket("o", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn launchpads_validate_org_and_launchpad_id() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "list_launchpads", |bad| c.list_launchpads(bad));
    probe!(f, "get_launchpad launchpad", |bad| c
        .get_launchpad("o", bad));
    probe!(f, "delete_launchpad launchpad", |bad| c
        .delete_launchpad("o", bad));
    probe!(f, "publish_launchpad launchpad", |bad| c
        .publish_launchpad("o", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn deployments_validate_org_and_deployment_ids() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "list_deployments", |bad| c.list_deployments(bad));
    probe!(f, "get_deployment org", |bad| c.get_deployment(bad, "d"));
    probe!(f, "get_deployment deploy", |bad| c.get_deployment("o", bad));
    probe!(f, "delete_deployment deploy", |bad| c
        .delete_deployment("o", bad));
    probe!(f, "get_deployment_status deploy", |bad| c
        .get_deployment_status("o", bad));
    probe!(f, "get_deployment_build build", |bad| c
        .get_deployment_build("o", "d", bad));
    probe!(f, "delete_deployment_domain domain", |bad| c
        .delete_deployment_domain("o", "d", bad));
    probe!(f, "delete_deployment_volume volume", |bad| c
        .delete_deployment_volume("o", "d", bad));
    finish(&server, f).await;
}

#[tokio::test]
async fn managed_database_backups_validate_org_deployment_and_backup() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "list_managed_database_backups org", |bad| c
        .list_managed_database_backups(bad, "d"));
    probe!(f, "list_managed_database_backups deployment", |bad| c
        .list_managed_database_backups("o", bad));
    probe!(f, "delete_managed_database_backup backup", |bad| c
        .delete_managed_database_backup("o", "d", bad));
    finish(&server, f).await;
}

// ---------------------------------------------------------------- app-scoped platform routes (no org)

#[tokio::test]
async fn app_only_routes_validate_app_id() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "get_cdn_rules", |bad| c.get_cdn_rules(bad));
    probe!(f, "delete_config_entry", |bad| c
        .delete_config_entry(bad, "k", None));
    probe!(f, "purge_cdn", |bad| c.purge_cdn(bad));
    probe!(f, "list_envs", |bad| c.list_envs(bad));
    probe!(f, "get_config", |bad| c.get_config(bad));
    probe!(f, "delete_env env", |bad| c.delete_env("a", bad));
    probe!(f, "list_flags", |bad| c.list_flags(bad));
    probe!(f, "delete_flag flag", |bad| c.delete_flag("a", bad));
    probe!(f, "list_jobs", |bad| c.list_jobs(bad));
    probe!(f, "get_job job", |bad| c.get_job("a", bad));
    probe!(f, "cancel_job job", |bad| c.cancel_job("a", bad));
    probe!(f, "list_media_jobs", |bad| c.list_media_jobs(bad));
    probe!(f, "get_media_job job", |bad| c.get_media_job("a", bad));
    probe!(f, "list_queues", |bad| c.list_queues(bad));
    probe!(f, "delete_queue queue", |bad| c.delete_queue("a", bad));
    probe!(f, "list_schedules", |bad| c.list_schedules(bad));
    probe!(f, "delete_schedule schedule", |bad| c
        .delete_schedule("a", bad));
    probe!(f, "list_webhooks", |bad| c.list_webhooks(bad));
    probe!(f, "delete_webhook webhook", |bad| c
        .delete_webhook("a", bad));
    probe!(f, "list_deliveries webhook", |bad| c
        .list_deliveries("a", bad));
    probe!(f, "list_errors", |bad| c.list_errors(bad));
    probe!(f, "get_error group", |bad| c.get_error("a", bad));
    probe!(f, "list_alerts", |bad| c.list_alerts(bad));
    probe!(f, "delete_alert alert", |bad| c.delete_alert("a", bad));
    probe!(f, "create_signed_url", |bad| c
        .create_signed_url(bad, &json!({})));
    probe!(f, "get_signed_file app", |bad| c.get_signed_file(bad, "k"));
    finish(&server, f).await;
}

#[tokio::test]
async fn platform_id_routes_validate_the_id() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe!(f, "get_user", |bad| c.get_user(bad));
    probe!(f, "reset_password", |bad| c.reset_password(bad, &json!({})));
    probe!(f, "get_log", |bad| c.get_log(bad));
    probe!(f, "get_shard_group", |bad| c.get_shard_group(bad));
    probe!(f, "delete_shard_group", |bad| c.delete_shard_group(bad));
    probe!(f, "get_shard_move", |bad| c.get_shard_move(bad));
    probe!(f, "resume_shard_move", |bad| c.resume_shard_move(bad));
    probe!(f, "cancel_shard_move", |bad| c.cancel_shard_move(bad));
    probe!(f, "get_oauth_authorize_url provider", |bad| c
        .get_oauth_authorize_url(bad));
    probe!(f, "list_plan_addons plan", |bad| c.list_plan_addons(bad));
    finish(&server, f).await;
}

// ---------------------------------------------------------------- scoped clients

#[tokio::test]
async fn scoped_clients_inherit_the_validation() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    probe_oa!(f, "app(o, a).migrations().list", |o, a| c
        .app(o, a)
        .migrations()
        .list());
    probe_oa!(f, "app(o, a).records(c).list", |o, a| c
        .app(o, a)
        .records("posts")
        .query()
        .list());
    finish(&server, f).await;
}

// ---------------------------------------------------------------- normal ids are not over-rejected

#[tokio::test]
async fn realistic_ids_still_reach_the_server() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .mount(&server)
        .await;
    let c = CopepodClient::builder()
        .base_url(server.uri())
        .token("tok")
        .auto_refresh(false)
        .build()
        .unwrap();
    // UUIDs, slugs, and ids with `.`, `_`, `-`, `:` are all one plain segment.
    let ids: [(&str, &str); 3] = [
        (
            "0b8e6f0e-5a58-4a0b-9e2f-3f3c2f1d7a11",
            "6a1f5d7c-2b3e-4c9d-8f10-aa11bb22cc33",
        ),
        ("my-org", "my_app.v2"),
        ("org:1", "app-2"),
    ];
    for (o, a) in ids {
        c.list_products(o, a)
            .await
            .unwrap_or_else(|e| panic!("{o}/{a}: {e:?}"));
        c.list_deployments(o)
            .await
            .unwrap_or_else(|e| panic!("{o}: {e:?}"));
    }
    assert_eq!(server.received_requests().await.unwrap().len(), 6);
}

// Methods with no caller id in the path (nothing to validate, nothing probed): `list_actions`,
// `sync_actions`, `list_audit_logs`, `get_cache_stats`, the dashboard getters, `health_serving`,
// `list_logs`, `get_log_stats`, `cleanup_logs`, `list_orgs`, `create_org`, `list_plans_admin`,
// `create_plan`, `platform_auth` (login, MFA, setup: ids travel in the body), `list_users`,
// `create_user`, the platform `settings` getters, the instance-administration and cluster
// listings, `list_tickets`/`get_ticket_stats`, `oauth_callback` (query), and every create call
// whose id is only in the body.
