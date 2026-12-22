//! Answers whose shape the SDK had wrong, with bodies recorded from a real server.

use copepod_sdk::CopepodClient;
use serde_json::{json, to_value, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const AT: &str = "2026-12-22T23:30:09Z";

async fn answering(verb: &str, route: &str, body: Value) -> (MockServer, CopepodClient) {
    let server = MockServer::start().await;
    Mock::given(method(verb))
        .and(path(format!("/api/platform/{route}")))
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

fn support_ticket() -> Value {
    json!({
        "id": "t1", "org_id": "o1", "subject": "Help", "description": "It broke",
        "status": "open", "priority": "normal", "assigned_to": "u2", "created_by": "u1",
        "created": AT, "updated": AT
    })
}

#[tokio::test]
async fn a_sign_in_that_needs_a_second_factor_says_so() {
    let body = json!({ "mfa_required": true, "mfa_token": "pending-token" });
    let (_server, c) = answering("POST", "auth/login", body).await;
    let err = c.login("a@example.invalid", "pw").await.unwrap_err();
    assert!(err.to_string().contains("second factor"), "{err}");
    assert!(!format!("{err} {err:?}").contains("pending-token"));
}

#[tokio::test]
async fn billing_status_is_the_plan_and_its_entitlements() {
    let body = json!({
        "plan": "pro", "status": "active", "current_period_end": AT,
        "entitlements": [{ "feature_key": "apps", "limit_value": "5" }]
    });
    let (_server, c) = answering("GET", "orgs/o1/billing", body).await;
    let status = to_value(c.get_billing_status("o1").await.unwrap()).unwrap();
    assert_eq!(status["plan_id"], "pro");
    assert_eq!(status["status"], "active");
    assert_eq!(status["current_period_end"], AT);
    assert_eq!(status["entitlements"][0]["limit_value"], "5");
}

#[tokio::test]
async fn checkout_reads_the_payment_and_its_address() {
    let body = json!({ "payment_id": "tr_1", "checkout_url": "https://pay.example/tr_1" });
    let (_server, c) = answering("POST", "orgs/o1/billing/checkout", body).await;
    let session = c
        .create_checkout_idempotent("o1", "order-1", &json!({}))
        .await
        .unwrap();
    assert_eq!(session.id, "tr_1");
    assert_eq!(session.url, "https://pay.example/tr_1");
}

#[tokio::test]
async fn assigning_a_role_reads_the_acknowledgement() {
    let route = "orgs/o1/apps/a1/users/u1/roles";
    let (_server, c) = answering("POST", route, json!({ "assigned": true })).await;
    let answer = c
        .assign_role("o1", "a1", "u1", &json!({ "role_id": "r1" }))
        .await
        .unwrap();
    assert_eq!(to_value(answer).unwrap(), json!({ "assigned": true }));
}

#[tokio::test]
async fn a_support_ticket_comes_out_of_its_envelope() {
    let body = json!({ "ticket": support_ticket(), "comments": [] });
    let (_server, c) = answering("GET", "orgs/o1/support/tickets/t1", body).await;
    let ticket = c.get_support_ticket("o1", "t1").await.unwrap();
    assert_eq!(ticket.id, "t1");
    assert_eq!(ticket.assigned_to_id.as_deref(), Some("u2"));
    assert_eq!(ticket.user_id, "u1");
}

#[tokio::test]
async fn cdn_rules_come_out_of_their_envelope() {
    let rule = json!({
        "id": "c1", "app_id": "a1", "cache_control": "max-age=60", "allowed_origins": "*",
        "custom_headers": "{}", "created": AT, "updated": AT
    });
    let (_server, c) = answering("GET", "apps/a1/cdn", json!({ "cdn": rule })).await;
    assert_eq!(
        to_value(c.get_cdn_rules("a1").await.unwrap()).unwrap(),
        rule
    );
}

#[tokio::test]
async fn an_app_without_cdn_rules_has_none() {
    let (_server, c) = answering("GET", "apps/a1/cdn", json!({ "cdn": null })).await;
    assert!(to_value(c.get_cdn_rules("a1").await.unwrap())
        .unwrap()
        .is_null());
}

#[tokio::test]
async fn a_new_service_account_carries_its_key_once() {
    let body = json!({ "id": "s1", "name": "ci", "description": "", "api_key": "cpd_secret", "created": AT });
    let (_server, c) = answering("POST", "orgs/o1/service-accounts", body).await;
    let made = c
        .create_service_account("o1", &json!({ "name": "ci" }))
        .await
        .unwrap();
    assert!(!format!("{made:?}").contains("cpd_secret"));
    assert_eq!(to_value(made).unwrap()["api_key"], "cpd_secret");
}

#[tokio::test]
async fn a_rebalance_on_one_node_reports_what_it_moved() {
    let route = "cluster/rebalance/execute";
    let idle = json!({ "executed": 0, "message": "groups are already balanced" });
    let (_server, c) = answering("POST", route, idle).await;
    assert_eq!(c.execute_rebalance().await.unwrap().accepted, 0);

    let moved = json!({
        "executed": 1, "move_ids": ["mv-1"], "message": "1 shard(s) moved",
        "moves": [{ "move_id": "mv-1", "shard_id": "s1", "assignment_epoch": 2 }]
    });
    let (_server, c) = answering("POST", route, moved).await;
    let done = c.execute_rebalance().await.unwrap();
    assert_eq!(done.accepted, 1);
    assert_eq!(done.move_ids, ["mv-1"]);
}

#[tokio::test]
async fn resources_hold_every_disk() {
    let body = json!({ "disk": [{ "path": "/", "total_bytes": 100, "used_bytes": 40, "available_bytes": 60 }] });
    let (_server, c) = answering("GET", "dashboard/resources", body).await;
    let disk = &to_value(c.get_resources().await.unwrap()).unwrap()["disk"][0];
    assert_eq!(disk["path"], "/");
    assert_eq!(disk["total"], 100);
    assert_eq!(disk["used"], 40);
    assert_eq!(disk["available"], 60);
}

#[tokio::test]
async fn dashboard_stats_hold_the_last_day_of_requests() {
    let body = json!({
        "total_users": 1, "total_apps": 1, "total_orgs": 1,
        "requests_24h": 19, "errors_24h": 2, "avg_duration_ms_24h": 1.5
    });
    let (_server, c) = answering("GET", "dashboard/stats", body.clone()).await;
    let stats = to_value(c.get_dashboard_stats().await.unwrap()).unwrap();
    for key in ["requests_24h", "errors_24h", "avg_duration_ms_24h"] {
        assert_eq!(stats[key], body[key], "{key}");
    }
}

#[tokio::test]
async fn a_platform_user_has_an_avatar_url() {
    let body = json!({
        "id": "u1", "email": "a@example.invalid", "name": "A", "verified": true, "status": "active",
        "avatar_url": "https://cdn.example/a.png", "created": AT, "updated": AT
    });
    let (_server, c) = answering("GET", "users/u1", body).await;
    let user = to_value(c.get_user("u1").await.unwrap()).unwrap();
    assert_eq!(user["avatar_url"], "https://cdn.example/a.png");
}

#[tokio::test]
async fn an_error_group_holds_its_samples() {
    let sample = json!({
        "id": "s1", "group_id": "g1", "app_id": "a1", "received_at": AT, "release": "1.0.0",
        "platform": "web", "message": "boom", "stack": "at x", "context": "{}"
    });
    let body = json!({
        "id": "g1", "app_id": "a1", "fingerprint": "f", "message": "boom", "first_seen": AT,
        "last_seen": AT, "count": 1, "status": "open", "metadata": "{}", "samples": [sample]
    });
    let (_server, c) = answering("GET", "apps/a1/errors/g1", body).await;
    let group = to_value(c.get_error("a1", "g1").await.unwrap()).unwrap();
    assert_eq!(group["samples"], json!([sample]));
}

#[test]
fn an_audit_row_reads_the_servers_names() {
    let row: copepod_sdk::AuditLogEntry = serde_json::from_value(json!({
        "id": "l1", "actor_id": "u1", "actor_type": "user", "action": "org.update",
        "resource_type": "org", "resource_id": "o1", "metadata": {}, "ip": "127.0.0.1", "created": AT
    }))
    .unwrap();
    assert_eq!(row.user_id.as_deref(), Some("u1"));
    assert_eq!(row.ip_address.as_deref(), Some("127.0.0.1"));
    assert_eq!(row.created_at, AT);
}

#[tokio::test]
async fn the_challenge_of_a_sign_in_finishes_it() {
    let body = json!({ "mfa_required": true, "mfa_token": "pending-token" });
    let (_server, c) = answering("POST", "auth/login", body).await;
    let err = c.login("a@example.invalid", "pw").await.unwrap_err();
    assert_eq!(err.mfa_challenge().unwrap().mfa_token, "pending-token");
    assert!(copepod_sdk::CopepodError::Auth("x".into())
        .mfa_challenge()
        .is_none());
}

#[tokio::test]
async fn a_config_entry_is_deleted_by_its_key() {
    for (env, query) in [
        (None, "key=theme%26x"),
        (Some("staging"), "key=theme%26x&env=staging"),
    ] {
        let (server, c) = answering("DELETE", "apps/a1/config", json!({ "deleted": true })).await;
        c.delete_config_entry("a1", "theme&x", env).await.unwrap();
        let sent = server.received_requests().await.unwrap();
        assert_eq!(sent[0].url.query(), Some(query));
    }
}

#[tokio::test]
async fn a_support_ticket_can_keep_its_comments() {
    let comment = json!({ "id": "c1", "ticket_id": "t1", "author_id": "u2", "body": "Looking", "created": AT });
    let body = json!({ "ticket": support_ticket(), "comments": [comment] });
    let (_server, c) = answering("GET", "orgs/o1/support/tickets/t1", body).await;
    let detail = c
        .get_support_ticket_with_comments("o1", "t1")
        .await
        .unwrap();
    assert_eq!(detail.ticket.subject, "Help");
    assert_eq!(detail.comments[0].content, "Looking");
    assert_eq!(detail.comments[0].user_id, "u2");
}

#[test]
fn an_org_checkout_body_has_the_servers_fields() {
    let body = copepod_sdk::OrgCheckoutRequest {
        plan: "pro".into(),
        amount_cents: 900,
        currency: "EUR".into(),
        redirect_url: None,
    };
    let sent = json!({ "plan": "pro", "amount_cents": 900, "currency": "EUR" });
    assert_eq!(to_value(body).unwrap(), sent);
}

#[tokio::test]
async fn paid_changes_send_the_callers_key() {
    let session = json!({ "payment_id": "tr_1", "checkout_url": "https://pay.example/tr_1" });
    let (checkout, c) = answering("POST", "orgs/o1/billing/checkout", session).await;
    c.create_checkout_idempotent("o1", "order-1", &json!({}))
        .await
        .unwrap();

    let change = "orgs/o1/apps/a1/auth/users/me/subscription/change";
    let (plan, c) = answering("POST", change, json!({})).await;
    let body = serde_json::from_value(json!({ "target_plan": "pro" })).unwrap();
    // The answer's own fields do not matter here.
    let _ = c
        .change_app_user_plan_idempotent("o1", "a1", "users", "order-1", &body)
        .await;

    let addons = "orgs/o1/apps/a1/subscription/addons";
    let (add, c) = answering("POST", addons, json!({})).await;
    let _ = c
        .add_subscription_addon_idempotent("o1", "a1", "export", "order-1")
        .await;
    let one = format!("{addons}/export");
    let (cancel, c) = answering("DELETE", &one, json!({ "cancelled": 1 })).await;
    c.cancel_subscription_addon_idempotent("o1", "a1", "export", "order-1")
        .await
        .unwrap();

    for server in [&checkout, &plan, &add, &cancel] {
        let sent = server.received_requests().await.unwrap();
        assert_eq!(sent[0].headers["idempotency-key"], "order-1");
    }
    let refused = c
        .create_checkout_idempotent("o1", "not a key", &json!({}))
        .await;
    assert!(matches!(
        refused,
        Err(copepod_sdk::CopepodError::InvalidArgument(_))
    ));
}
