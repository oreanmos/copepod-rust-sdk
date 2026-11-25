use copepod_sdk::{
    CopepodClient, CopepodError, UploadOptions, MEDIA_BUSY_CODE, UNSUPPORTED_MEDIA_TYPE_CODE,
};
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const UPLOAD: &str = "/api/platform/orgs/org/apps/app/files/notes/rec/photo.jpg";
const USAGE: &str = "/api/platform/orgs/org/apps/app/auth/users/me/storage";

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("tok")
        .auto_refresh(false)
        .build()
        .unwrap()
}

async fn upload(
    client: &CopepodClient,
    opts: &UploadOptions,
) -> Result<copepod_sdk::UploadedFile, CopepodError> {
    client
        .upload_file_with_options(
            "org",
            "app",
            "notes",
            "rec",
            vec![1, 2, 3],
            "photo.jpg",
            "image/jpeg",
            opts,
        )
        .await
}

fn full_body() -> serde_json::Value {
    json!({"key":"k1","filename":"photo.jpg","size_bytes":412345,"content_type":"image/jpeg",
           "media_kind":"image","original_bytes":4012345,"optimised":true,
           "width":2048,"height":1536,"expires_at":null})
}

#[tokio::test]
async fn upload_with_transient_option_sends_retention_query() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(UPLOAD))
        .and(query_param("retention", "transient"))
        .and(header("authorization", "Bearer tok"))
        .and(header("content-type", "image/jpeg"))
        .respond_with(ResponseTemplate::new(200).set_body_json(full_body()))
        .expect(1)
        .mount(&server)
        .await;
    upload(&client(&server), &UploadOptions { transient: true })
        .await
        .unwrap();
}

#[tokio::test]
async fn upload_without_options_sends_no_query() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(UPLOAD))
        .and(header("authorization", "Bearer tok"))
        .respond_with(|req: &Request| {
            assert!(
                req.url.query().is_none(),
                "unexpected query {:?}",
                req.url.query()
            );
            ResponseTemplate::new(200).set_body_json(full_body())
        })
        .expect(1)
        .mount(&server)
        .await;
    upload(&client(&server), &UploadOptions::default())
        .await
        .unwrap();
}

#[tokio::test]
async fn uploaded_file_parses_optimisation_fields() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(UPLOAD))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "key":"k1","filename":"photo.jpg","size_bytes":412345,"content_type":"image/jpeg",
            "media_kind":"image","original_bytes":4012345,"optimised":true,
            "width":2048,"height":1536,"expires_at":"2026-11-27T10:00:00Z"})))
        .mount(&server)
        .await;
    let f = upload(&client(&server), &UploadOptions::default())
        .await
        .unwrap();
    assert_eq!(f.key, "k1");
    assert_eq!(f.size_bytes, 412345);
    assert_eq!(f.content_type.as_deref(), Some("image/jpeg"));
    assert_eq!(f.media_kind.as_deref(), Some("image"));
    assert_eq!(f.original_bytes, Some(4012345));
    assert_eq!(f.optimised, Some(true));
    assert_eq!((f.width, f.height), (Some(2048), Some(1536)));
    assert_eq!(f.expires_at.as_deref(), Some("2026-11-27T10:00:00Z"));
}

#[tokio::test]
async fn uploaded_file_parses_old_server_shape() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(UPLOAD))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"key":"k1","filename":"photo.jpg","size_bytes":99})),
        )
        .mount(&server)
        .await;
    let f = upload(&client(&server), &UploadOptions::default())
        .await
        .unwrap();
    assert_eq!(f.size_bytes, 99);
    assert!(f.content_type.is_none() && f.media_kind.is_none() && f.original_bytes.is_none());
    assert!(f.optimised.is_none() && f.width.is_none() && f.height.is_none());
    assert!(f.expires_at.is_none());
}

#[tokio::test]
async fn me_storage_usage_sends_bearer_and_parses() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(USAGE))
        .and(header("authorization", "Bearer tok"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "used_bytes":412000000,"limit_bytes":null,"file_count":812,
            "by_kind":{"image":380000000,"audio":12000000,"other":20000000},
            "optimised_saved_bytes":2300000000u64,"computed_at":"2026-11-02T10:00:00Z"})))
        .expect(1)
        .mount(&server)
        .await;
    let u = client(&server)
        .me_storage_usage("org", "app", "users")
        .await
        .unwrap();
    assert_eq!(u.used_bytes, 412_000_000);
    assert_eq!(u.limit_bytes, None);
    assert_eq!(u.file_count, 812);
    assert_eq!(
        (u.by_kind.image, u.by_kind.audio, u.by_kind.other),
        (380_000_000, 12_000_000, 20_000_000)
    );
    assert_eq!(u.optimised_saved_bytes, 2_300_000_000u64);
    assert_eq!(u.computed_at, "2026-11-02T10:00:00Z");
}

#[tokio::test]
async fn me_storage_usage_parses_numeric_limit() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(USAGE))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "used_bytes":1,"limit_bytes":1000000000,"file_count":1,
            "by_kind":{"image":1,"audio":0,"other":0},
            "optimised_saved_bytes":0,"computed_at":"2026-11-02T10:00:00Z"})))
        .mount(&server)
        .await;
    let u = client(&server)
        .me_storage_usage("org", "app", "users")
        .await
        .unwrap();
    assert_eq!(u.limit_bytes, Some(1_000_000_000));
}

#[tokio::test]
async fn me_storage_usage_rejects_empty_ids() {
    let server = MockServer::start().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;
    let c = client(&server);
    for (o, a, col) in [
        ("", "app", "users"),
        ("org", "", "users"),
        ("org", "app", ""),
    ] {
        let err = c.me_storage_usage(o, a, col).await.unwrap_err();
        assert!(matches!(err, CopepodError::InvalidArgument(_)), "{err:?}");
    }
}

async fn failing_upload(status: u16, body: serde_json::Value) -> CopepodError {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(UPLOAD))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(&server)
        .await;
    upload(&client(&server), &UploadOptions::default())
        .await
        .unwrap_err()
}

#[tokio::test]
async fn unsupported_media_type_exposes_code() {
    let err = failing_upload(
        415,
        json!({"status":415,"code":"unsupported_media_type",
        "message":"SVG images can't be uploaded","reason":"svg","detected_type":"image/svg+xml",
        "allowed_types":["image/png"]}),
    )
    .await;
    assert_eq!(err.api_status(), Some(415));
    assert_eq!(
        err.media_rejection_code(),
        Some(UNSUPPORTED_MEDIA_TYPE_CODE)
    );
    assert!(!err.is_media_busy());
}

#[tokio::test]
async fn media_busy_is_detected() {
    let err = failing_upload(
        503,
        json!({"status":503,"code":"media_busy",
        "message":"We're processing a lot of uploads right now.","retry_after_secs":10}),
    )
    .await;
    assert!(err.is_media_busy());
    assert_eq!(err.media_rejection_code(), Some(MEDIA_BUSY_CODE));
}

#[tokio::test]
async fn other_422_is_not_media_rejection() {
    let err = failing_upload(
        422,
        json!({"status":422,"code":"validation_failed","message":"bad"}),
    )
    .await;
    assert_eq!(err.media_rejection_code(), None);
    assert!(!err.is_media_busy());
}
