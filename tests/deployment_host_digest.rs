//! RED tests for multi-app-operations S11 section E: `default_host` on the
//! deployment PATCH and response, and `image_tag`/`image_digest` on the
//! release history entries (server contract: `DeploymentView` /
//! `DeployedAppUpdate.default_host` in copepod-models `deployed_app.rs`,
//! `list_deployment_history` in
//! `crates/copepod-api-deploy/src/handlers/deployment_history.rs` at 639600ca).

use copepod_sdk::{CopepodClient, DeploymentUpdate};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const DEP: &str = "/api/platform/orgs/o1/deployments/dep_1";

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("admin-token")
        .auto_refresh(false)
        .build()
        .unwrap()
}

/// The wire view of a deployment (`DeploymentView` on the server): every
/// `DeployedApp` field plus `registry_password_set` and the effective
/// `default_host`.
fn deployment_json(default_host: bool) -> serde_json::Value {
    json!({
        "id": "dep_1",
        "org_id": "o1",
        "name": "web",
        "slug": "web",
        "image": "registry.example/team/app",
        "tag": "latest",
        "replicas": 1,
        "cpu_request": "250m",
        "cpu_limit": "500m",
        "memory_request": "256Mi",
        "memory_limit": "512Mi",
        "port": 8080,
        "health_check_path": "/health",
        "status": "running",
        "last_deployed_at": "2026-12-09T10:00:00Z",
        "current_image": "registry.example/team/app@sha256:aa",
        "namespace": "ns-1",
        "webhook_token": "tok",
        "webhook_enabled": true,
        "created": "2026-12-01T00:00:00Z",
        "updated": "2026-12-09T10:00:00Z",
        "registry_password_set": false,
        "default_host": default_host
    })
}

#[tokio::test]
async fn update_deployment_sends_default_host_and_the_response_carries_the_effective_flag() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path(DEP))
        .and(header("Authorization", "Bearer admin-token"))
        .and(body_json(json!({ "default_host": true })))
        // The server answers with the effective flag, which may differ from
        // the requested one when a custom domain takes over the default host.
        .respond_with(ResponseTemplate::new(200).set_body_json(deployment_json(false)))
        .expect(1)
        .mount(&server)
        .await;

    let deployment = client(&server)
        .update_deployment(
            "o1",
            "dep_1",
            &DeploymentUpdate {
                default_host: Some(true),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert!(!deployment.default_host);
}

#[tokio::test]
async fn get_deployment_response_carries_default_host() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(DEP))
        .and(header("Authorization", "Bearer admin-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(deployment_json(true)))
        .expect(1)
        .mount(&server)
        .await;

    let deployment = client(&server).get_deployment("o1", "dep_1").await.unwrap();
    assert!(deployment.default_host);
}

#[tokio::test]
async fn list_deployment_history_entries_carry_image_tag_and_image_digest() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{DEP}/history")))
        .and(header("Authorization", "Bearer admin-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {
                "id": "log_2",
                "app_id": "dep_1",
                "action": "deploy",
                "status": "success",
                "message": "deployed",
                "image": "registry.example/team/app",
                "tag": "v1.2.3",
                "triggered_by": "user_1",
                "created": "2026-12-09T10:00:00Z",
                "image_tag": "v1.2.3",
                "image_digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
            },
            {
                "id": "log_1",
                "app_id": "dep_1",
                "action": "redeploy",
                "status": "success",
                "message": "redeployed",
                "image": "registry.example/team/app",
                "tag": "latest",
                "triggered_by": null,
                "created": "2026-12-08T10:00:00Z",
                "image_tag": null,
                "image_digest": null
            }
        ])))
        .expect(1)
        .mount(&server)
        .await;

    let history = client(&server)
        .list_deployment_history("o1", "dep_1")
        .await
        .unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].image_tag.as_deref(), Some("v1.2.3"));
    assert_eq!(
        history[0].image_digest.as_deref(),
        Some("sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
    );
    // A release resolved without a registry answer carries nulls.
    assert_eq!(history[1].image_tag, None);
    assert_eq!(history[1].image_digest, None);
}
