//! RED tests for multi-app-operations S11 section B: env vars bound to an API
//! key (`from_api_key`) and the masked read-back (server contract:
//! `EnvVarInput` in copepod-models `deployed_app.rs` and
//! `crates/copepod-api-deploy/src/handlers/deployment_env.rs` at 639600ca).

use copepod_sdk::{CopepodClient, CopepodError, EnvVarBulkSet, EnvVarInput};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ENV: &str = "/api/platform/orgs/o1/deployments/dep_1/env";

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("admin-token")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn binding_input() -> EnvVarBulkSet {
    EnvVarBulkSet {
        vars: vec![EnvVarInput {
            key: "API_TOKEN".to_string(),
            value: None,
            from_api_key: Some("key_9".to_string()),
            is_secret: true,
        }],
    }
}

#[tokio::test]
async fn set_env_binding_sends_from_api_key_and_no_value() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path(ENV))
        .and(header("Authorization", "Bearer admin-token"))
        // Exactly the server's `EnvVarInput` wire shape: no `value` key at all.
        .and(body_json(json!({
            "vars": [{"key": "API_TOKEN", "from_api_key": "key_9", "is_secret": true}]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{
            "id": "var_1",
            "app_id": "dep_1",
            "key": "API_TOKEN",
            "value": "********",
            "is_secret": true,
            "scope": "all",
            "created": "2026-12-09T10:00:00Z",
            "from_api_key": "key_9",
            "rotated": true
        }])))
        .expect(1)
        .mount(&server)
        .await;

    let vars = client(&server)
        .set_deployment_env("o1", "dep_1", &binding_input())
        .await
        .unwrap();
    assert_eq!(vars.len(), 1);
    assert_eq!(vars[0].key, "API_TOKEN");
    assert_eq!(vars[0].value, "********");
    assert!(vars[0].is_secret);
    assert_eq!(vars[0].from_api_key.as_deref(), Some("key_9"));
}

#[tokio::test]
async fn list_env_shows_a_bound_var_masked_with_from_api_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(ENV))
        .and(header("Authorization", "Bearer admin-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {
                "id": "var_1",
                "app_id": "dep_1",
                "key": "API_TOKEN",
                "value": "********",
                "is_secret": true,
                "scope": "all",
                "created": "2026-12-09T10:00:00Z",
                "from_api_key": "key_9"
            },
            {
                "id": "var_2",
                "app_id": "dep_1",
                "key": "PLAIN",
                "value": "hello",
                "is_secret": false,
                "scope": "all",
                "created": "2026-12-09T10:00:00Z"
            }
        ])))
        .expect(1)
        .mount(&server)
        .await;

    let vars = client(&server)
        .list_deployment_env("o1", "dep_1")
        .await
        .unwrap();
    assert_eq!(vars.len(), 2);
    let bound = &vars[0];
    assert_eq!(bound.value, "********");
    assert_eq!(bound.from_api_key.as_deref(), Some("key_9"));
    assert!(bound.is_secret);
    let plain = &vars[1];
    assert_eq!(plain.value, "hello");
    assert_eq!(plain.from_api_key, None);
}

#[tokio::test]
async fn set_env_rejects_a_var_with_neither_value_nor_from_api_key_client_side() {
    // No mock mounted: any network attempt fails differently, so
    // InvalidArgument proves the exactly-one-of check runs before the wire.
    let server = MockServer::start().await;
    let body = EnvVarBulkSet {
        vars: vec![EnvVarInput {
            key: "API_TOKEN".to_string(),
            value: None,
            from_api_key: None,
            is_secret: true,
        }],
    };
    let err = client(&server)
        .set_deployment_env("o1", "dep_1", &body)
        .await
        .unwrap_err();
    assert!(
        matches!(err, CopepodError::InvalidArgument(_)),
        "a var with neither value nor from_api_key must be refused, got {err:?}"
    );
}
