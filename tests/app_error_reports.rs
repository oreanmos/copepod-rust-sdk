//! RED tests for multi-app-operations S11 section F: app error reports
//! (server contract: `POST .../errors/reports` in
//! `crates/copepod-api-data/src/handlers/app_errors/ingest.rs` at 639600ca —
//! `X-API-Key` only with the `errors:write` scope, 202 `{accepted, rejected}`).

use chrono::{TimeZone, Utc};
use copepod_sdk::{CopepodClient, CopepodError, ErrorReport, ErrorReportBatch, ErrorReportSource};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const REPORTS: &str = "/api/platform/orgs/o1/apps/a1/errors/reports";

/// API-key client that also holds a platform token: the route must send
/// `X-API-Key` and never the bearer.
fn api_key_client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("platform-token-that-must-not-be-sent")
        .api_key("app-secret")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn report_item() -> ErrorReport {
    ErrorReport {
        kind: "TypeError".to_string(),
        message: "boom".to_string(),
        stack: Some("at f (app.js:1:2)".to_string()),
        source: ErrorReportSource::Client,
        release: Some("1.2.3".to_string()),
        platform: None,
        context: Some(json!({ "route": "/checkout" })),
        occurred_at: Utc.with_ymd_and_hms(2026, 12, 9, 10, 0, 0).unwrap(),
        fingerprint: None,
    }
}

#[tokio::test]
async fn report_errors_posts_batch_with_x_api_key_and_parses_202() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(REPORTS))
        .and(header("X-API-Key", "app-secret"))
        .and(body_json(json!({
            "items": [{
                "kind": "TypeError",
                "message": "boom",
                "stack": "at f (app.js:1:2)",
                "source": "client",
                "release": "1.2.3",
                "context": { "route": "/checkout" },
                "occurred_at": "2026-12-09T10:00:00Z"
            }, {
                "kind": "RangeError",
                "message": "bad",
                "source": "server",
                "occurred_at": "2026-12-09T10:01:00Z"
            }]
        })))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({
            "accepted": 1,
            "rejected": [{"index": 1, "code": "invalid_item"}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let mut second = report_item();
    second.kind = "RangeError".to_string();
    second.message = "bad".to_string();
    second.stack = None;
    second.source = ErrorReportSource::Server;
    second.release = None;
    second.context = None;
    second.occurred_at = Utc.with_ymd_and_hms(2026, 12, 9, 10, 1, 0).unwrap();
    let batch = ErrorReportBatch {
        items: vec![report_item(), second],
    };

    let response = api_key_client(&server)
        .report_errors("o1", "a1", &batch)
        .await
        .unwrap();
    assert_eq!(response.accepted, 1);
    assert_eq!(response.rejected.len(), 1);
    assert_eq!(response.rejected[0].index, 1);
    assert_eq!(response.rejected[0].code, "invalid_item");
}

#[tokio::test]
async fn report_errors_without_an_api_key_fails_client_side() {
    let server = MockServer::start().await;
    let client = CopepodClient::builder()
        .base_url(server.uri())
        .token("platform-token")
        .auto_refresh(false)
        .build()
        .unwrap();
    // No mock mounted: the call must fail before any request with Auth.
    let err = client
        .report_errors(
            "o1",
            "a1",
            &ErrorReportBatch {
                items: vec![report_item()],
            },
        )
        .await
        .unwrap_err();
    assert!(
        matches!(err, CopepodError::Auth(_)),
        "report_errors without an API key must fail with Auth, got {err:?}"
    );
}

#[tokio::test]
async fn report_errors_maps_401_when_no_key_is_accepted() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(REPORTS))
        .and(header("X-API-Key", "app-secret"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "status": 401,
            "message": "unauthorized"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let err = api_key_client(&server)
        .report_errors(
            "o1",
            "a1",
            &ErrorReportBatch {
                items: vec![report_item()],
            },
        )
        .await
        .unwrap_err();
    assert_eq!(err.api_status(), Some(401));
}

#[tokio::test]
async fn report_errors_maps_403_for_a_key_without_the_errors_write_scope() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(REPORTS))
        .and(header("X-API-Key", "app-secret"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({
            "status": 403,
            "message": "API key requires the 'errors:write' scope"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let err = api_key_client(&server)
        .report_errors(
            "o1",
            "a1",
            &ErrorReportBatch {
                items: vec![report_item()],
            },
        )
        .await
        .unwrap_err();
    assert_eq!(err.api_status(), Some(403));
}

#[tokio::test]
async fn report_errors_maps_429_rate_limited() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(REPORTS))
        .and(header("X-API-Key", "app-secret"))
        .respond_with(ResponseTemplate::new(429).set_body_json(json!({
            "status": 429,
            "code": "rate_limited",
            "error": "rate_limited",
            "message": "error report rate limit reached for this app (600 reports a minute per node)"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let err = api_key_client(&server)
        .report_errors(
            "o1",
            "a1",
            &ErrorReportBatch {
                items: vec![report_item()],
            },
        )
        .await
        .unwrap_err();
    assert_eq!(err.api_status(), Some(429));
    assert_eq!(err.api_code(), Some("rate_limited"));
}
