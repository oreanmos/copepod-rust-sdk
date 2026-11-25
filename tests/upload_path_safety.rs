use copepod_sdk::{CopepodClient, CopepodError, UploadOptions};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("tok")
        .auto_refresh(false)
        .build()
        .unwrap()
}

#[tokio::test]
async fn filename_is_one_encoded_segment() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(
            "/api/platform/orgs/o/apps/a/files/c/r/a%3Fretention%3Dtransient%23x%2F..%25.jpg",
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"key":"k","filename":"f","size_bytes":1})),
        )
        .expect(2)
        .mount(&server)
        .await;
    let c = client(&server);
    let name = "a?retention=transient#x/..%.jpg";
    c.upload_file("o", "a", "c", "r", vec![1], name, "image/jpeg")
        .await
        .unwrap();
    c.upload_file_with_options(
        "o",
        "a",
        "c",
        "r",
        vec![1],
        name,
        "image/jpeg",
        &UploadOptions::default(),
    )
    .await
    .unwrap();
    for req in server.received_requests().await.unwrap() {
        assert!(req.url.query().is_none(), "{}", req.url);
    }
}

#[tokio::test]
async fn bad_ids_and_filenames_send_nothing() {
    let server = MockServer::start().await;
    let c = client(&server);
    let cases = [
        ("../x", "a", "c", "r", "f"),
        ("o", "a/b", "c", "r", "f"),
        ("o", "a", "", "r", "f"),
        ("o", "a", "c", "..", "f"),
        ("o", "a", "c", "r", ".."),
        ("o", "a", "c", "r", "."),
        ("o", "a", "c", "r", ""),
    ];
    for (o, a, col, r, f) in cases {
        let e = c
            .upload_file(o, a, col, r, vec![], f, "x/y")
            .await
            .unwrap_err();
        assert!(matches!(e, CopepodError::InvalidArgument(_)), "{e:?}");
        let e = c
            .upload_file_with_options(o, a, col, r, vec![], f, "x/y", &UploadOptions::default())
            .await
            .unwrap_err();
        assert!(matches!(e, CopepodError::InvalidArgument(_)), "{e:?}");
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}
