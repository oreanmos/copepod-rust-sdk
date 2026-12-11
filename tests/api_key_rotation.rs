//! RED tests for multi-app-operations S11 section A: API key rotation,
//! lifecycle fields and the forced revoke (server contract:
//! `POST .../api-keys/{key_id}/rotate` in copepod at 639600ca, handler
//! `crates/copepod-api-deploy/src/handlers/api_key_rotate.rs`, revoke query
//! `force` in `crates/copepod-api-data/src/handlers/api_keys.rs`).

use chrono::{TimeZone, Utc};
use copepod_sdk::{ApiKeyCreate, CopepodClient, CopepodError, RotateApiKeyRequest};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEYS: &str = "/api/platform/orgs/o1/apps/a1/api-keys";

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("admin-token")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn expires_at() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 6, 1, 0, 0, 0).unwrap()
}

/// The wire shape of one key on the list route: `ApiKey` fields plus the
/// lifecycle fields (`expires_at`, `rotated_from`, `last_used`) and
/// `bound_deployments` (copepod-models `ApiKeyWithLifecycle`).
fn key_with_lifecycle_json() -> serde_json::Value {
    json!({
        "id": "key_1",
        "app_id": "a1",
        "name": "ci",
        "key_prefix": "cpd_01234567",
        "scopes": ["errors:write"],
        "created": "2026-12-01T00:00:00Z",
        "last_used": "2026-12-09T09:00:00Z",
        "revoked_at": null,
        "expires_at": "2027-06-01T00:00:00Z",
        "rotated_from": null,
        "bound_deployments": [
            {"deployment_id": "dep_1", "slug": "web", "env_key": "API_TOKEN"}
        ]
    })
}

#[tokio::test]
async fn rotate_api_key_posts_rotate_route_with_bearer_and_parses_201() {
    let server = MockServer::start().await;
    let mut created = key_with_lifecycle_json();
    created["id"] = json!("key_2");
    created["key_prefix"] = json!("cpd_89abcdef");
    created["rotated_from"] = json!("key_1");
    created["key"] = json!("cpd_89abcdef0123456789abcdef0123456789abcdef0123456789abcdef");
    Mock::given(method("POST"))
        .and(path(format!("{KEYS}/key_1/rotate")))
        .and(header("Authorization", "Bearer admin-token"))
        .and(body_json(json!({
            "grace_hours": 48,
            "expires_at": "2027-06-01T00:00:00Z"
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "id": created["id"],
            "app_id": created["app_id"],
            "name": created["name"],
            "key_prefix": created["key_prefix"],
            "scopes": created["scopes"],
            "created": created["created"],
            "last_used": created["last_used"],
            "revoked_at": created["revoked_at"],
            "expires_at": created["expires_at"],
            "rotated_from": created["rotated_from"],
            "bound_deployments": created["bound_deployments"],
            "key": created["key"],
            "old_key_expires_at": "2026-12-10T10:00:00Z",
            "redeployed": ["dep_1", "dep_2"]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let response = client(&server)
        .rotate_api_key(
            "o1",
            "a1",
            "key_1",
            &RotateApiKeyRequest {
                grace_hours: Some(48),
                expires_at: Some(expires_at()),
            },
        )
        .await
        .unwrap();

    assert_eq!(response.created.api_key.id, "key_2");
    assert_eq!(
        response.created.api_key.rotated_from.as_deref(),
        Some("key_1")
    );
    assert!(response.created.key.starts_with("cpd_89abcdef"));
    assert_eq!(
        response.old_key_expires_at,
        Utc.with_ymd_and_hms(2026, 12, 10, 10, 0, 0).unwrap()
    );
    assert_eq!(
        response.redeployed,
        vec!["dep_1".to_string(), "dep_2".to_string()]
    );
}

#[tokio::test]
async fn rotate_api_key_omits_unset_optional_fields_from_the_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{KEYS}/key_1/rotate")))
        .and(header("Authorization", "Bearer admin-token"))
        .and(body_json(json!({})))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "id": "key_2",
            "app_id": "a1",
            "name": "ci",
            "key_prefix": "cpd_89abcdef",
            "scopes": ["errors:write"],
            "created": "2026-12-09T10:00:00Z",
            "last_used": null,
            "revoked_at": null,
            "expires_at": null,
            "rotated_from": "key_1",
            "bound_deployments": [],
            "key": "cpd_89abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "old_key_expires_at": "2026-12-10T10:00:00Z",
            "redeployed": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    let response = client(&server)
        .rotate_api_key("o1", "a1", "key_1", &RotateApiKeyRequest::default())
        .await
        .unwrap();
    assert!(response.redeployed.is_empty());
}

#[tokio::test]
async fn rotate_api_key_rejects_grace_hours_outside_1_to_168_before_any_request() {
    // No mock is mounted: any network attempt would fail with an HTTP error,
    // not InvalidArgument, so this proves the validation is client-side.
    let server = MockServer::start().await;
    let client = client(&server);
    for bad in [0, 169, 1000] {
        let err = client
            .rotate_api_key(
                "o1",
                "a1",
                "key_1",
                &RotateApiKeyRequest {
                    grace_hours: Some(bad),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err();
        assert!(
            matches!(err, CopepodError::InvalidArgument(_)),
            "grace_hours {bad} must be refused with InvalidArgument, got {err:?}"
        );
    }
}

#[tokio::test]
async fn rotate_api_key_maps_409_key_not_rotatable() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{KEYS}/key_1/rotate")))
        .and(header("Authorization", "Bearer admin-token"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "status": 409,
            "code": "key_not_rotatable",
            "error": "key_not_rotatable",
            "message": "the key is revoked, expired, or already rotated"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let err = client(&server)
        .rotate_api_key("o1", "a1", "key_1", &RotateApiKeyRequest::default())
        .await
        .unwrap_err();
    assert_eq!(err.api_status(), Some(409));
    assert_eq!(err.api_code(), Some("key_not_rotatable"));
}

#[tokio::test]
async fn list_api_keys_parses_lifecycle_fields_and_bound_deployments() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(KEYS))
        .and(header("Authorization", "Bearer admin-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([key_with_lifecycle_json()])))
        .expect(1)
        .mount(&server)
        .await;

    let keys = client(&server).list_api_keys("o1", "a1").await.unwrap();
    assert_eq!(keys.len(), 1);
    let key = &keys[0];
    assert_eq!(
        key.expires_at,
        Some(Utc.with_ymd_and_hms(2027, 6, 1, 0, 0, 0).unwrap())
    );
    assert_eq!(key.rotated_from, None);
    assert_eq!(
        key.last_used,
        Some(Utc.with_ymd_and_hms(2026, 12, 9, 9, 0, 0).unwrap())
    );
    assert_eq!(key.bound_deployments.len(), 1);
    assert_eq!(key.bound_deployments[0].deployment_id, "dep_1");
    assert_eq!(key.bound_deployments[0].slug, "web");
    assert_eq!(key.bound_deployments[0].env_key, "API_TOKEN");
}

#[tokio::test]
async fn create_api_key_sends_expires_at_in_the_request_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(KEYS))
        .and(header("Authorization", "Bearer admin-token"))
        .and(body_json(json!({
            "name": "ci",
            "scopes": ["errors:write"],
            "expires_at": "2027-06-01T00:00:00Z"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json({
            let mut created = key_with_lifecycle_json();
            created["key"] = json!("cpd_01234567890abcdef");
            created
        }))
        .expect(1)
        .mount(&server)
        .await;

    let mut body = ApiKeyCreate::new("ci").with_scope("errors:write");
    body.expires_at = Some(expires_at());
    let created = client(&server)
        .create_api_key("o1", "a1", &body)
        .await
        .unwrap();
    assert_eq!(created.api_key.key_prefix, "cpd_01234567");
    assert_eq!(
        created.api_key.expires_at,
        Some(Utc.with_ymd_and_hms(2027, 6, 1, 0, 0, 0).unwrap())
    );
}

#[tokio::test]
async fn revoke_api_key_forced_sends_force_true_query_param() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path(format!("{KEYS}/key_1")))
        .and(query_param("force", "true"))
        .and(header("Authorization", "Bearer admin-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "ok": true })))
        .expect(1)
        .mount(&server)
        .await;

    client(&server)
        .revoke_api_key_forced("o1", "a1", "key_1")
        .await
        .unwrap();
}

#[tokio::test]
async fn revoke_api_key_surfaces_409_api_key_bound_without_force() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path(format!("{KEYS}/key_1")))
        .and(header("Authorization", "Bearer admin-token"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "status": 409,
            "code": "api_key_bound",
            "error": "api_key_bound",
            "message": "api key 'key_1' is bound to deployment env vars (dep_1/API_TOKEN); pass ?force=true to revoke anyway"
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Documents the server contract on the un-forced path; the error mapping
    // itself already exists, the red part of this slice is the forced variant.
    let err = client(&server)
        .revoke_api_key("o1", "a1", "key_1")
        .await
        .unwrap_err();
    assert_eq!(err.api_status(), Some(409));
    assert_eq!(err.api_code(), Some("api_key_bound"));
}
