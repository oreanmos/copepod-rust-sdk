//! The dashboard series and the plan lists as a real server answers them.

use copepod_sdk::CopepodClient;
use serde_json::{json, Value};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("tok")
        .auto_refresh(false)
        .build()
        .unwrap()
}

async fn dashboard(name: &str, body: Value) -> (MockServer, CopepodClient) {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/api/platform/dashboard/{name}")))
        .and(query_param("hours", "24"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .expect(1)
        .mount(&server)
        .await;
    let c = client(&server).await;
    (server, c)
}

#[tokio::test]
async fn dashboard_graphs_are_one_object() {
    let (_server, c) = dashboard(
        "graphs",
        json!({
            "hours": 24,
            "hourly_distribution": [{ "hour": "2026-12-22T22:00:00Z", "count": 55 }],
            "status_distribution": [{ "status_group": "2xx", "count": 50 }],
            "top_handlers": [{ "handler_group": "collections", "handler_action": "create", "count": 2 }]
        }),
    )
    .await;
    let graphs = c.get_dashboard_graphs(24).await.unwrap();
    assert_eq!(graphs.hours, 24);
    assert_eq!(graphs.hourly_distribution[0].count, 55);
    assert_eq!(graphs.status_distribution[0].status_group, "2xx");
    assert_eq!(graphs.top_handlers[0].handler_action, "create");
}

#[tokio::test]
async fn server_metrics_are_one_object() {
    let (_server, c) = dashboard(
        "server-metrics",
        json!({
            "hours": 24,
            "points": [{ "timestamp": "2026-12-22T22:32:59Z", "cpu_percent": 5.1, "memory_used_bytes": 15935442944u64, "memory_total_bytes": 50511110144u64 }]
        }),
    )
    .await;
    let metrics = c.get_server_metrics(24).await.unwrap();
    assert_eq!(metrics.hours, 24);
    assert_eq!(metrics.points[0].memory_total_bytes, 50511110144);
}

#[tokio::test]
async fn both_plan_lists_read_the_platform_plans() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/platform/plans"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{
            "id": "plan_trial", "app_id": null, "name": "Trial", "slug": "trial", "description": "Free trial",
            "price_monthly": 900, "price_yearly": null, "currency": "EUR",
            "features": { "display_features": [], "entitlements": { "max_devices": 1 }, "highlighted": false },
            "limits": {}, "active": true, "sort_order": 0, "trial_duration_days": null, "mollie_plan_id": null,
            "created": "2026-12-22T22:32:54Z", "updated": "2026-12-05T00:00:00Z"
        }])))
        .expect(2)
        .mount(&server)
        .await;
    let c = client(&server).await;

    let admin = c.list_plans_admin().await.unwrap();
    assert_eq!((admin.page, admin.total_items), (1, 1));
    let plan = &admin.items[0];
    assert_eq!(plan.slug.as_deref(), Some("trial"));
    assert_eq!((plan.price_monthly, plan.price_yearly), (Some(900), None));
    assert_eq!(plan.currency.as_deref(), Some("EUR"));
    assert_eq!(plan.active, Some(true));
    assert_eq!(plan.features["entitlements"]["max_devices"], 1);

    assert_eq!(c.list_plans("o1").await.unwrap()[0].id, "plan_trial");
}
