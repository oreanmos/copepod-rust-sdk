//! Log statistics, log cleanup and the action matrix, on the routes and in the shapes a real
//! server has.

use copepod_sdk::CopepodClient;
use serde_json::{json, Value};
use wiremock::matchers::{body_json, method, path, query_param};
use wiremock::{Mock, MockBuilder, MockServer, ResponseTemplate};

const MATRIX: &str = "/api/platform/orgs/o1/apps/a1/action-matrix";

async fn answering(mock: MockBuilder, body: Value) -> (MockServer, CopepodClient) {
    let server = MockServer::start().await;
    mock.respond_with(ResponseTemplate::new(200).set_body_json(body))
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

#[tokio::test]
async fn log_stats_hold_the_totals_and_the_series() {
    let (_server, c) = answering(
        Mock::given(method("GET")).and(path("/api/platform/logs/stats")),
        json!({
            "hours": 24,
            "stats": {
                "total_requests": 136, "success_count": 130, "error_count": 5, "exception_count": 1,
                "avg_duration_ms": 2.0588235294117645, "requests_last_24h": 136, "errors_last_24h": 6
            },
            "hourly_distribution": [{ "hour": "2026-12-22T22:00:00Z", "count": 136 }],
            "status_distribution": [{ "status_group": "2xx", "count": 130 }],
            "top_handlers": [{ "handler_group": "roles", "handler_action": "list", "count": 7 }]
        }),
    )
    .await;
    let stats = c.get_log_stats().await.unwrap();
    assert_eq!(stats.hours, 24);
    assert_eq!(stats.stats.total_requests, 136);
    assert_eq!(stats.stats.errors_last_24h, 6);
    assert!(stats.stats.avg_duration_ms > 2.0);
    assert_eq!(stats.hourly_distribution[0].count, 136);
    assert_eq!(stats.status_distribution[0].status_group, "2xx");
    assert_eq!(stats.top_handlers[0].handler_group, "roles");
}

#[tokio::test]
async fn cleanup_logs_deletes_with_the_days_in_the_query() {
    let (_server, c) = answering(
        Mock::given(method("DELETE"))
            .and(path("/api/platform/logs/cleanup"))
            .and(query_param("days", "30")),
        json!({ "deleted": 12, "retention_days": 30 }),
    )
    .await;
    assert_eq!(c.cleanup_logs(30).await.unwrap()["deleted"], 12);
}

#[tokio::test]
async fn the_action_matrix_is_read_and_written_at_action_matrix() {
    let (_server, c) = answering(
        Mock::given(method("GET")).and(path(MATRIX)),
        json!([{
            "action_key": "records.create", "name": "Create record", "handler_group": "records",
            "is_public": false, "allowed_role_ids": ["r1"]
        }]),
    )
    .await;
    let matrix = c.get_action_matrix("o1", "a1").await.unwrap();
    assert_eq!(matrix[0]["allowed_role_ids"][0], "r1");

    let body = json!({ "role_ids": ["r1"] });
    let (_server, c) = answering(
        Mock::given(method("PUT"))
            .and(path(format!("{MATRIX}/records.create")))
            .and(body_json(&body)),
        json!({ "updated": true }),
    )
    .await;
    let answer = c
        .update_action_matrix("o1", "a1", "records.create", &body)
        .await
        .unwrap();
    assert_eq!(answer["updated"], true);
}
