//! The content media library (copepod reference.md §7 "Media", §12).

use copepod_sdk::{ContentMediaQuery, ContentMediaUpdate, CopepodClient, CopepodError};
use serde_json::{json, Value};
use wiremock::matchers::{
    any, body_json, header, header_exists, method, path, query_param, query_param_is_missing,
};
use wiremock::{Mock, MockBuilder, MockServer, ResponseTemplate};

const C: &str = "/api/platform/orgs/o1/apps/a1/content";
const TOO_BIG: usize = 25 * 1024 * 1024 + 1;

fn key_client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .api_key("cms-key")
        .auto_refresh(false)
        .build()
        .unwrap()
}

fn media(rev: u32) -> Value {
    json!({ "id": "m_3s", "rev": rev, "filename": "three.png", "mime": "image/png", "size": 4,
            "width": 1600, "height": 750, "alt": "Three servers", "caption": "", "public": false,
            "url": "/api/platform/orgs/o1/apps/a1/content/delivery/media/m_3s/1/three.png",
            "created": "2026-11-26T09:12:00Z", "updated": "2026-12-03T11:20:00Z" })
}

fn route(verb: &str, suffix: &str) -> MockBuilder {
    Mock::given(method(verb))
        .and(path(format!("{C}{suffix}")))
        .and(header("x-api-key", "cms-key"))
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

async fn sent_bodies(server: &MockServer) -> Vec<String> {
    let requests = server.received_requests().await.unwrap();
    requests
        .iter()
        .map(|r| String::from_utf8_lossy(&r.body).into_owned())
        .collect()
}

#[tokio::test]
async fn list_media_sends_the_query_and_reads_counts() {
    let server = MockServer::start().await;
    route("GET", "/media")
        .and(query_param("q", "server room"))
        .and(query_param("filter", "no_alt"))
        .and(query_param("page", "2"))
        .and(query_param("per_page", "50"))
        .respond_with(ok(json!({
            "items": [media(1)], "page": 2, "per_page": 50, "total_items": 51, "total_pages": 2,
            "counts": { "all": 51, "pictures": 50, "documents": 1, "unused": 3, "no_alt": 2 } })))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);
    let query = ContentMediaQuery {
        q: Some("server room".into()),
        filter: Some("no_alt".into()),
        page: Some(2),
        per_page: Some(50),
    };

    let list = client.list_content_media("o1", "a1", &query).await.unwrap();
    let scoped = client.app("o1", "a1").content();

    assert_eq!(scoped.list_media(&query).await.unwrap(), list);
    assert_eq!(list.items[0].width, Some(1600));
    assert_eq!(list.counts["no_alt"], 2);
}

#[tokio::test]
async fn upload_sends_multipart_with_alt() {
    let server = MockServer::start().await;
    route("POST", "/media")
        .and(header_exists("content-type"))
        .respond_with(ResponseTemplate::new(201).set_body_json(media(1)))
        .expect(3)
        .mount(&server)
        .await;
    let client = key_client(&server);
    let scoped = client.app("o1", "a1").content();

    let made = client
        .upload_content_media(
            "o1",
            "a1",
            b"PNG!".to_vec(),
            "three.png",
            "image/png",
            Some("Three servers"),
            Some("Cap"),
        )
        .await
        .unwrap();
    scoped
        .upload_media(b"PNG!".to_vec(), "three.png", "image/png", None, None)
        .await
        .unwrap();
    scoped
        .upload_media(
            vec![0; TOO_BIG - 1],
            "max.pdf",
            "application/pdf",
            None,
            None,
        )
        .await
        .unwrap();

    assert_eq!(made.rev, 1);
    let bodies = sent_bodies(&server).await;
    for wanted in [
        "name=\"file\"; filename=\"three.png\"",
        "Content-Type: image/png",
        "PNG!",
        "name=\"alt\"",
        "Three servers",
        "name=\"caption\"",
    ] {
        assert!(bodies[0].contains(wanted), "missing {wanted}");
    }
    assert!(!bodies[1].contains("name=\"alt\""));
    assert!(!bodies[1].contains("name=\"caption\""));
}

#[tokio::test]
async fn svg_empty_and_too_big_files_are_refused_before_sending() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ok(media(1)))
        .expect(0)
        .mount(&server)
        .await;
    let c = key_client(&server);
    let cases = [
        (b"<svg/>".to_vec(), "a.svg", "image/svg+xml"),
        (b"<svg/>".to_vec(), "a.svg", "IMAGE/SVG+XML; charset=utf-8"),
        (Vec::new(), "a.png", "image/png"),
        (vec![0; TOO_BIG], "a.png", "image/png"),
        (b"x".to_vec(), " ", "image/png"),
        (b"x".to_vec(), "a.png", "not a type"),
    ];

    for (bytes, filename, mime) in cases {
        let upload = c
            .upload_content_media("o1", "a1", bytes.clone(), filename, mime, None, None)
            .await
            .unwrap_err();
        let replace = c
            .replace_content_media_file("o1", "a1", "m_3s", bytes, filename, mime)
            .await
            .unwrap_err();
        for err in [upload, replace] {
            assert!(
                matches!(err, CopepodError::InvalidArgument(_)),
                "{filename} {mime}: {err:?}"
            );
        }
    }
}

#[tokio::test]
async fn get_media_reads_where_it_is_used() {
    let server = MockServer::start().await;
    let mut detail = media(1);
    detail["used_in"] = json!([ { "entry_id": "e1", "type": "blog", "title": "Hello",
                                  "field": "cover", "live": true } ]);
    route("GET", "/media/m_3s")
        .respond_with(ok(detail))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);

    let found = client.get_content_media("o1", "a1", "m_3s").await.unwrap();
    let scoped = client.app("o1", "a1").content();

    assert_eq!(scoped.get_media("m_3s").await.unwrap(), found);
    assert_eq!(found.media.id, "m_3s");
    assert_eq!(found.used_in[0].type_name, "blog");
    assert!(found.used_in[0].live);
}

#[tokio::test]
async fn update_media_sends_only_what_is_set() {
    let server = MockServer::start().await;
    route("PATCH", "/media/m_3s")
        .and(body_json(json!({ "alt": "" })))
        .respond_with(ok(media(1)))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);
    let update = ContentMediaUpdate {
        alt: Some(String::new()),
        caption: None,
    };

    client
        .update_content_media("o1", "a1", "m_3s", &update)
        .await
        .unwrap();
    client
        .app("o1", "a1")
        .content()
        .update_media("m_3s", &update)
        .await
        .unwrap();
}

#[tokio::test]
async fn replace_puts_the_new_file() {
    let server = MockServer::start().await;
    route("PUT", "/media/m_3s/file")
        .respond_with(ok(media(2)))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);

    let replaced = client
        .replace_content_media_file("o1", "a1", "m_3s", b"NEW".to_vec(), "n.png", "image/png")
        .await
        .unwrap();
    client
        .app("o1", "a1")
        .content()
        .replace_media_file("m_3s", b"NEW".to_vec(), "n.png", "image/png")
        .await
        .unwrap();

    assert_eq!(replaced.rev, 2);
    let body = &sent_bodies(&server).await[0];
    assert!(body.contains("name=\"file\"; filename=\"n.png\""));
}

#[tokio::test]
async fn delete_media_accepts_204() {
    let server = MockServer::start().await;
    route("DELETE", "/media/m_3s")
        .respond_with(ResponseTemplate::new(204))
        .expect(2)
        .mount(&server)
        .await;
    let client = key_client(&server);

    client
        .delete_content_media("o1", "a1", "m_3s")
        .await
        .unwrap();
    client
        .app("o1", "a1")
        .content()
        .delete_media("m_3s")
        .await
        .unwrap();
}

#[tokio::test]
async fn delete_media_in_use_lists_the_entries() {
    let server = MockServer::start().await;
    route("DELETE", "/media/m_3s")
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "code": "content_media_in_use", "message": "m",
            "details": { "used_in": [ { "entry_id": "e1", "type": "blog", "title": "Hello",
                                        "field": "cover", "live": false } ] } })))
        .mount(&server)
        .await;

    let err = key_client(&server)
        .delete_content_media("o1", "a1", "m_3s")
        .await
        .unwrap_err();

    assert!(err.is_content_media_in_use());
    assert_eq!(err.api_details().unwrap()["used_in"][0]["entry_id"], "e1");
}

#[tokio::test]
async fn view_media_returns_the_bytes() {
    let server = MockServer::start().await;
    route("GET", "/media/m_3s/view")
        .and(query_param("width", "400"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"small".to_vec()))
        .expect(2)
        .mount(&server)
        .await;
    route("GET", "/media/m_3s/view")
        .and(query_param_is_missing("width"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"full".to_vec()))
        .expect(1)
        .mount(&server)
        .await;
    route("GET", "/media/m_no/view")
        .respond_with(ResponseTemplate::new(404).set_body_json(
            json!({ "code": "content_media_not_found", "message": "No such file." }),
        ))
        .mount(&server)
        .await;
    let client = key_client(&server);
    let scoped = client.app("o1", "a1").content();

    let small = client
        .view_content_media("o1", "a1", "m_3s", Some(400))
        .await
        .unwrap();
    scoped.view_media("m_3s", Some(400)).await.unwrap();
    let full = scoped.view_media("m_3s", None).await.unwrap();
    let err = client
        .view_content_media("o1", "a1", "m_no", None)
        .await
        .unwrap_err();

    assert_eq!(&small[..], b"small");
    assert_eq!(&full[..], b"full");
    assert!(err.is_content_media_not_found(), "{err:?}");
}

#[tokio::test]
async fn a_session_client_sends_the_bearer_and_no_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{C}/media")))
        .and(header("authorization", "Bearer admin-token"))
        .respond_with(ResponseTemplate::new(201).set_body_json(media(1)))
        .expect(1)
        .mount(&server)
        .await;
    let client = CopepodClient::builder()
        .base_url(server.uri())
        .token("admin-token")
        .api_key("cms-key")
        .auto_refresh(false)
        .build()
        .unwrap();

    client
        .upload_content_media("o1", "a1", b"x".to_vec(), "a.png", "image/png", None, None)
        .await
        .unwrap();

    let requests = server.received_requests().await.unwrap();
    assert!(!requests[0].headers.contains_key("x-api-key"));
}

#[tokio::test]
async fn invalid_ids_are_refused_before_sending() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ok(media(1)))
        .expect(0)
        .mount(&server)
        .await;
    let c = key_client(&server);
    let id = "a/b";
    let update = ContentMediaUpdate::default();
    let too_many = ContentMediaQuery {
        per_page: Some(101),
        ..Default::default()
    };

    let errors = [
        c.list_content_media(id, "a1", &ContentMediaQuery::default())
            .await
            .unwrap_err(),
        c.list_content_media("o1", "a1", &too_many)
            .await
            .unwrap_err(),
        c.get_content_media("o1", "a1", id).await.unwrap_err(),
        c.update_content_media("o1", "a1", id, &update)
            .await
            .unwrap_err(),
        c.replace_content_media_file("o1", "a1", id, b"x".to_vec(), "a.png", "image/png")
            .await
            .unwrap_err(),
        c.delete_content_media("o1", "a1", id).await.unwrap_err(),
        c.view_content_media("o1", "a1", id, None)
            .await
            .unwrap_err(),
    ];

    for (i, err) in errors.iter().enumerate() {
        assert!(
            matches!(err, CopepodError::InvalidArgument(_)),
            "call {i}: {err:?}"
        );
    }
}
