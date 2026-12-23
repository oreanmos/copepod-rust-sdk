//! Ticket attachments: how the file, its type and its name travel, and how both answers are read.

use copepod_sdk::{CopepodClient, CopepodError};
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ATTACHMENTS: &str = "/api/platform/orgs/org/apps/app/tickets/t1/attachments";

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("tok")
        .auto_refresh(false)
        .build()
        .unwrap()
}

/// Upload `name` and return the `Content-Disposition` the server received.
async fn sent_name(name: &str) -> String {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(ATTACHMENTS))
        .and(header("authorization", "Bearer tok"))
        .and(header("content-type", "image/png"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "a1", "ticket_id": "t1", "file_name": name,
            "stored_key": "app/_ticket_attachments/t1/5f0c.png", "content_type": "image/png",
            "file_size": 3, "uploaded_by": "u1", "created": "2026-12-23T10:15:00Z"
        })))
        .mount(&server)
        .await;
    let row = client(&server)
        .upload_attachment("org", "app", "t1", vec![1, 2, 3], name, "image/png")
        .await
        .unwrap();
    assert_eq!((row.file_name.as_str(), row.file_size), (name, 3));
    let request = &server.received_requests().await.unwrap()[0];
    assert_eq!(request.body, [1, 2, 3]);
    let value = request.headers.get("content-disposition").unwrap();
    value.to_str().expect("plain ASCII").to_string()
}

#[tokio::test]
async fn a_plain_name_is_sent_as_it_is() {
    assert_eq!(
        sent_name("screen shot.png").await,
        "attachment; filename=\"screen shot.png\""
    );
}

#[tokio::test]
async fn any_other_name_is_also_sent_encoded() {
    for (name, want) in [
        (
            "schermata è.png",
            "attachment; filename=\"schermata _.png\"; filename*=UTF-8''schermata%20%C3%A8.png",
        ),
        // macOS puts a narrow no-break space before AM and PM.
        (
            "Screenshot 10.15.00\u{202f}AM.png",
            "attachment; filename=\"Screenshot 10.15.00_AM.png\"; filename*=UTF-8''Screenshot%2010.15.00%E2%80%AFAM.png",
        ),
        (
            "say \"hi\"\\.png",
            "attachment; filename=\"say _hi__.png\"; filename*=UTF-8''say%20%22hi%22%5C.png",
        ),
    ] {
        assert_eq!(sent_name(name).await, want);
    }
}

#[tokio::test]
async fn a_name_with_control_characters_is_refused_before_sending() {
    let server = MockServer::start().await;
    let refused = client(&server)
        .upload_attachment("org", "app", "t1", vec![1], "a\r\nX: 1.png", "image/png")
        .await;
    assert!(
        matches!(refused, Err(CopepodError::InvalidArgument(_))),
        "{refused:?}"
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_download_is_the_bytes_and_a_refusal_keeps_its_code() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("{ATTACHMENTS}/a1")))
        .respond_with(ResponseTemplate::new(200).set_body_bytes([1, 2, 3]))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(ATTACHMENTS))
        .respond_with(ResponseTemplate::new(413).set_body_json(json!({
            "code": "support_attachment_too_large", "message": "file must be at most 2 bytes"
        })))
        .mount(&server)
        .await;
    let c = client(&server);
    let bytes = c.download_attachment("org", "app", "t1", "a1").await;
    assert_eq!(bytes.unwrap().as_ref(), [1, 2, 3]);
    let refused = c
        .upload_attachment("org", "app", "t1", vec![1, 2, 3], "a.txt", "text/plain")
        .await;
    match refused {
        Err(CopepodError::Api { status, code, .. }) => {
            assert_eq!(status, 413);
            assert_eq!(code.as_deref(), Some("support_attachment_too_large"));
        }
        other => panic!("{other:?}"),
    }
}
