//! List answers as a real server sends them. Only some routes answer with a page object: others
//! send a bare array, or `{ "items": [...] }` with no page fields. Every one reads as a
//! `ListResult`; the missing page fields describe one full page. The rows below were recorded
//! from a server (ids shortened).

use copepod_sdk::{CopepodClient, CopepodError};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const T: &str = "2026-12-22T22:33:26Z";

async fn answering(route: &str, body: Value) -> (MockServer, CopepodClient) {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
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

/// Calls a list method against `$body` and checks that its one row and the page fields read.
macro_rules! reads_one_row {
    ($route:expr, $body:expr, |$c:ident| $call:expr) => {{
        let (_server, $c) = answering($route, $body).await;
        let list = $call
            .await
            .unwrap_or_else(|e| panic!("{}: {e:?}", stringify!($call)));
        assert_eq!(list.items.len(), 1, "{}", stringify!($call));
        assert_eq!((list.page, list.per_page), (1, 1), "{}", stringify!($call));
        assert_eq!(
            (list.total_items, list.total_pages),
            (1, 1),
            "{}",
            stringify!($call)
        );
        list.items.into_iter().next().unwrap()
    }};
}

#[tokio::test]
async fn bare_arrays_of_organisations_and_people() {
    let org = json!([{ "id": "o1", "name": "Probe Org", "slug": "probe-org", "role": "owner", "created": T, "updated": T }]);
    assert_eq!(
        reads_one_row!("orgs", org, |c| c.list_orgs()).name,
        "Probe Org"
    );

    let app = json!([{
        "id": "a1", "org_id": "o1", "name": "Probe", "slug": "probe", "schema_version": 0, "settings": {},
        "shard_mode": "app", "status": "active", "allowed_origins": [], "created": T, "updated": T
    }]);
    assert_eq!(
        reads_one_row!("orgs/o1/apps", app, |c| c.list_apps("o1")).id,
        "a1"
    );

    let member = json!([{ "user_id": "u1", "email": "a@x.test", "name": "Admin", "role": "owner", "created": T }]);
    let member = reads_one_row!("orgs/o1/members", member, |c| c.list_org_members("o1"));
    assert_eq!(member.role, "owner");

    let invite = json!([{
        "id": "i1", "org_id": "o1", "email": "b@x.test", "role": "member", "invited_by": "u1",
        "status": "pending", "expires": T, "created": T
    }]);
    let invite = reads_one_row!("orgs/o1/invites", invite, |c| c.list_invites("o1"));
    assert_eq!(invite.status, "pending");

    let user = json!([{ "id": "u1", "email": "a@x.test", "name": "Admin", "avatar_url": null, "status": "active", "verified": false, "created": T, "updated": T }]);
    assert_eq!(
        reads_one_row!("users", user, |c| c.list_users()).email,
        "a@x.test"
    );
}

#[tokio::test]
async fn bare_arrays_of_roles() {
    let role = json!([{ "id": "r1", "app_id": "a1", "name": "editor", "description": "d", "is_system": false, "user_count": 1, "created": T, "updated": T }]);
    let role = reads_one_row!("orgs/o1/apps/a1/roles", role, |c| c.list_roles("o1", "a1"));
    assert_eq!(role.name, "editor");

    let given = json!([{ "app_id": "a1", "user_id": "u1", "role_id": "r1", "role_name": "editor", "created": T }]);
    let given = reads_one_row!("orgs/o1/apps/a1/users/u1/roles", given, |c| c
        .list_user_roles("o1", "a1", "u1"));
    assert_eq!(given.role_id, "r1");
}

#[tokio::test]
async fn items_alone_for_an_organisation() {
    let one = |row: Value| json!({ "items": [row] });

    let row = one(
        json!({ "id": "b1", "org_id": "o1", "name": "b", "storage_driver": "local", "config": "{}", "created": T, "updated": T }),
    );
    reads_one_row!("orgs/o1/buckets", row, |c| c.list_buckets("o1"));

    // No org_id: the server leaves it out of this list.
    let row = one(
        json!({ "id": "e1", "feature_key": "seats", "limit_value": "5", "source": "plan", "created": T }),
    );
    let entitlement = reads_one_row!("orgs/o1/entitlements", row, |c| c.get_entitlements("o1"));
    assert_eq!(entitlement.feature_key, "seats");

    let row = one(
        json!({ "id": "p1", "org_id": "o1", "resource_type": "logs", "retention_days": 30, "action": "delete", "enabled": true, "created": T, "updated": T }),
    );
    reads_one_row!("orgs/o1/retention", row, |c| c
        .list_retention_policies("o1"));

    let row = one(json!({
        "id": "x1", "org_id": "o1", "app_id": null, "scope": "org", "format": "json", "status": "pending", "output_path": null,
        "error": null, "requested_by": "u1", "created": T, "completed_at": null, "expires_at": null
    }));
    reads_one_row!("orgs/o1/exports", row, |c| c.list_exports("o1"));

    let row = one(json!({
        "id": "d1", "org_id": "o1", "request_type": "export", "subject_email": "b@x.test", "subject_id": null,
        "status": "pending", "result": "{}", "requested_by": "u1", "created": T, "completed_at": null
    }));
    reads_one_row!("orgs/o1/dsar", row, |c| c.list_dsar_requests("o1"));

    let row = one(
        json!({ "id": "r1", "org_id": "o1", "name": "r", "description": "d", "permissions": "[]", "created": T, "updated": T }),
    );
    reads_one_row!("orgs/o1/roles", row, |c| c.list_iam_roles("o1"));

    let row = one(
        json!({ "id": "p1", "org_id": "o1", "role_id": "r1", "subject_type": "user", "subject_id": "u1", "app_id": null, "created": T }),
    );
    reads_one_row!("orgs/o1/policy-bindings", row, |c| c
        .list_policy_bindings("o1"));

    let row = one(
        json!({ "id": "s1", "org_id": "o1", "name": "sa", "description": "d", "active": true, "last_used": null, "created": T, "updated": T }),
    );
    reads_one_row!("orgs/o1/service-accounts", row, |c| c
        .list_service_accounts("o1"));

    let row = one(
        json!({ "id": "m1", "org_id": "o1", "name": "m", "body": "b", "created": T, "updated": T }),
    );
    reads_one_row!("orgs/o1/support/macros", row, |c| c.list_macros("o1"));

    let row = one(json!({
        "id": "t1", "org_id": "o1", "subject": "s", "description": "d", "status": "open", "priority": "normal",
        "assigned_to": null, "created_by": "u1", "created": T, "updated": T
    }));
    reads_one_row!("orgs/o1/support/tickets", row, |c| c
        .list_support_tickets("o1"));
}

#[tokio::test]
async fn items_alone_for_an_app() {
    let one = |row: Value| json!({ "items": [row] });

    let row = one(
        json!({ "id": "e1", "app_id": "a1", "name": "Prod", "slug": "prod", "config": "{}", "created": T, "updated": T }),
    );
    reads_one_row!("apps/a1/envs", row, |c| c.list_envs("a1"));

    // No app_id: the server leaves it out of this list.
    let row = one(
        json!({ "id": "c1", "env": "production", "key": "K", "value": "v", "secret": false, "version": 1, "created": T, "updated": T }),
    );
    let entry = reads_one_row!("apps/a1/config", row, |c| c.get_config("a1"));
    assert_eq!(entry.key, "K");

    let row = one(json!({
        "id": "j1", "app_id": "a1", "queue_id": "q1", "job_type": "webhook", "payload": "{}", "status": "pending", "attempts": 0,
        "max_attempts": 3, "run_at": null, "started_at": null, "completed_at": null, "error": null, "created": T
    }));
    reads_one_row!("apps/a1/jobs", row, |c| c.list_jobs("a1"));

    let row = one(json!({
        "id": "m1", "app_id": "a1", "source_key": "k", "operation": "resize", "params": "{}", "output_key": null,
        "status": "pending", "error": null, "created": T, "completed_at": null
    }));
    reads_one_row!("apps/a1/media/jobs", row, |c| c.list_media_jobs("a1"));

    let row = one(json!({
        "id": "g1", "app_id": "a1", "fingerprint": "f", "source": "client", "kind": "panic", "message": "boom", "platforms": "[\"web\"]",
        "first_release": "1", "last_release": "1", "first_seen": T, "last_seen": T, "count": 2, "status": "open"
    }));
    let group = reads_one_row!("apps/a1/errors", row, |c| c.list_errors("a1"));
    assert_eq!(group.count, 2);

    let row = one(
        json!({ "id": "l1", "app_id": "a1", "name": "al", "condition": "{}", "channels": "[]", "enabled": true, "created": T, "updated": T }),
    );
    reads_one_row!("apps/a1/alerts", row, |c| c.list_alerts("a1"));

    let row = one(json!({ "id": "q1", "app_id": "a1", "name": "q", "config": "{}", "created": T }));
    reads_one_row!("apps/a1/queues", row, |c| c.list_queues("a1"));

    let row = one(json!({
        "id": "s1", "app_id": "a1", "name": "s", "cron_expression": "0 0 * * *", "job_type": "webhook", "job_payload": "{}",
        "enabled": true, "last_run": null, "next_run": null, "created": T, "updated": T
    }));
    reads_one_row!("apps/a1/schedules", row, |c| c.list_schedules("a1"));
}

#[tokio::test]
async fn app_users_are_read_from_the_app_users_routes() {
    let user = json!({ "id": "u1", "email": "a@x.test", "name": "User", "verified": 0, "totp_enabled": 0, "_roles": [], "_suspended": false, "created": T, "updated": T });
    let page = json!({ "page": 2, "per_page": 30, "total_items": 31, "total_pages": 2, "items": [user], "collection_name": "users" });
    let (_server, c) = answering("orgs/o1/apps/a1/app-users", page).await;
    let list = c.list_app_users("o1", "a1").await.unwrap();
    assert_eq!((list.page, list.total_items, list.items.len()), (2, 31, 1));

    // One user comes with their roles, stats and achievements around them.
    let one = json!({ "user": user, "roles": [], "stats": { "user_id": "u1", "login_count": 0 }, "achievements": [] });
    let (_server, c) = answering("orgs/o1/apps/a1/app-users/u1", one).await;
    assert_eq!(c.get_app_user("o1", "a1", "u1").await.unwrap().id, "u1");

    let (_server, c) = answering("orgs/o1/apps/a1/app-users/u1/stats", json!({ "xp": 1 })).await;
    c.get_user_stats("o1", "a1", "u1").await.unwrap();

    let (_server, c) = answering(
        "orgs/o1/apps/a1/app-users/u1/achievements",
        json!({ "items": [] }),
    )
    .await;
    c.get_user_achievements("o1", "a1", "u1").await.unwrap();
}

#[tokio::test]
async fn achievements_come_wrapped_in_items() {
    let body = json!({ "items": [{ "id": "h1", "name": "First", "description": "d", "icon": "", "trigger_type": "manual", "trigger_value": 0, "created": T }] });
    let (_server, c) = answering("orgs/o1/apps/a1/achievements", body).await;
    let list = c.list_achievements("o1", "a1").await.unwrap();
    assert_eq!(list[0]["name"], "First");
}

#[tokio::test]
async fn a_collection_keeps_its_type_and_fields() {
    let body = json!([{
        "id": "c1", "app_id": "a1", "name": "notes", "type": "base",
        "schema": [{ "name": "title", "type": "text", "required": true, "unique": false, "options": null }],
        "indexes": ["CREATE INDEX idx_notes_title ON notes (title)"], "rules": { "list": null },
        "shard_target": "app", "options": null, "created": T, "updated": T
    }]);
    let notes = reads_one_row!("orgs/o1/apps/a1/collections", body, |c| c
        .list_collections("o1", "a1"));
    assert_eq!(notes.collection_type.as_deref(), Some("base"));
    assert_eq!(notes.fields.len(), 1);
    assert_eq!(notes.fields[0].name, "title");
    assert!(notes.fields[0].required);
}

#[tokio::test]
async fn an_answer_without_items_or_with_a_bad_row_is_still_an_error() {
    let (_server, c) = answering("orgs", json!({ "page": 1 })).await;
    let error = c.list_orgs().await.unwrap_err();
    assert!(matches!(error, CopepodError::Http(_)), "{error:?}");
    assert!(format!("{error:?}").contains("items"), "{error:?}");

    let (_server, c) = answering("orgs", json!([{ "id": "o1" }])).await;
    let error = c.list_orgs().await.unwrap_err();
    assert!(format!("{error:?}").contains("name"), "{error:?}");
}

#[tokio::test]
async fn action_logs_are_read_under_the_servers_names() {
    let log = json!({
        "id": "l1", "app_id": "a1", "org_id": "o1", "user_id": "u1", "user_email": "a@x.test", "user_name": null,
        "category": "action", "handler_group": "collections", "handler_action": "list", "http_method": "GET",
        "request_path": "/api/platform/orgs/o1/apps/a1/collections", "query_string": null, "request_body": null,
        "status_code": 200, "duration_ms": 3, "is_success": true, "is_exception": false, "error_code": null,
        "exception_details": null, "message": null, "ip_address": "203.0.113.7", "user_agent": "", "created": T
    });
    let page =
        json!({ "items": [log], "page": 1, "per_page": 50, "total_items": 135, "total_pages": 3 });
    let (_server, c) = answering("logs", page).await;
    let list = c.list_logs().await.unwrap();
    assert_eq!((list.total_items, list.total_pages), (135, 3));
    let entry = &list.items[0];
    assert_eq!(entry.action, "list");
    assert_eq!(entry.ip.as_deref(), Some("203.0.113.7"));
    assert_eq!(entry.handler_group.as_deref(), Some("collections"));
    assert_eq!(entry.status_code, Some(200));

    let (_server, c) = answering("logs/l1", log).await;
    assert_eq!(c.get_log("l1").await.unwrap().action, "list");
}

#[tokio::test]
async fn actions_are_read_under_the_servers_names() {
    let body = json!([{
        "id": "n1", "action_key": "records.create", "name": "Create record", "description": "d",
        "handler_group": "records", "is_public": false, "created": T, "updated": T
    }]);
    let (_server, c) = answering("actions", body).await;
    let actions = c.list_actions().await.unwrap();
    assert_eq!(actions[0].key, "records.create");
    assert_eq!(actions[0].group.as_deref(), Some("records"));
}
