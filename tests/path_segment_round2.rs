//! Round 2 of the S7b review: ids with leading or trailing whitespace are refused (`Url::join`
//! trims trailing spaces, so `.. ` and `. ` would become dot segments), inner spaces still work,
//! and a non-ASCII auth collection works again on products, credit packs and storage packs.

use copepod_sdk::CopepodClient;
use copepod_sdk::CopepodError;
use serde_json::json;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

const PADDED: [&str; 5] = [".. ", ". ", " ..", "a ", " a"];

async fn setup() -> (MockServer, CopepodClient) {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&server)
        .await;
    let client = CopepodClient::builder()
        .base_url(server.uri())
        .token("tok")
        .api_key("key")
        .auto_refresh(false)
        .build()
        .unwrap();
    (server, client)
}

fn invalid<T: std::fmt::Debug>(r: &Result<T, CopepodError>) -> bool {
    matches!(r, Err(CopepodError::InvalidArgument(_)))
}

async fn paths(server: &MockServer) -> Vec<String> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| format!("{} {}", r.method, r.url.path()))
        .collect()
}

macro_rules! expect_invalid {
    ($f:ident, $label:expr, $call:expr) => {{
        let r = $call.await;
        if !invalid(&r) {
            $f.push(format!("{}: {:?}", $label, r));
        }
    }};
}

async fn finish(server: &MockServer, mut f: Vec<String>) {
    for p in paths(server).await {
        f.push(format!("request reached the server: {p}"));
    }
    assert!(f.is_empty(), "{} problem(s):\n{}", f.len(), f.join("\n"));
}

#[tokio::test]
async fn padded_ids_are_refused_on_apps_records_files_products_and_spaces() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    for bad in PADDED {
        // org and app positions
        expect_invalid!(f, format!("delete_app org {bad:?}"), c.delete_app(bad, "a"));
        expect_invalid!(f, format!("delete_app app {bad:?}"), c.delete_app("o", bad));
        expect_invalid!(
            f,
            format!("list_spaces app {bad:?}"),
            c.list_spaces("o", bad)
        );
        expect_invalid!(
            f,
            format!("list_spaces org {bad:?}"),
            c.list_spaces(bad, "a")
        );
        expect_invalid!(
            f,
            format!("delete_product org {bad:?}"),
            c.delete_product(bad, "a", "p")
        );
        expect_invalid!(
            f,
            format!("delete_product app {bad:?}"),
            c.delete_product("o", bad, "p")
        );
        expect_invalid!(
            f,
            format!("delete_product product {bad:?}"),
            c.delete_product("o", "a", bad)
        );
        // records
        expect_invalid!(
            f,
            format!("delete_record org {bad:?}"),
            c.delete_record(bad, "a", "posts", "r")
        );
        expect_invalid!(
            f,
            format!("delete_record collection {bad:?}"),
            c.delete_record("o", "a", bad, "r")
        );
        expect_invalid!(
            f,
            format!("delete_record record {bad:?}"),
            c.delete_record("o", "a", "posts", bad)
        );
        expect_invalid!(
            f,
            format!("records().list collection {bad:?}"),
            c.records("o", "a", bad).list()
        );
        expect_invalid!(
            f,
            format!("records().list app {bad:?}"),
            c.records("o", bad, "posts").list()
        );
        expect_invalid!(
            f,
            format!("records().get_one {bad:?}"),
            c.records("o", "a", "posts").get_one(bad)
        );
        // files
        expect_invalid!(
            f,
            format!("delete_file filename {bad:?}"),
            c.delete_file("o", "a", "posts", "r", bad)
        );
        expect_invalid!(
            f,
            format!("delete_file record {bad:?}"),
            c.delete_file("o", "a", "posts", bad, "f.png")
        );
        expect_invalid!(
            f,
            format!("download_file filename {bad:?}"),
            c.download_file("o", "a", "posts", "r", bad)
        );
    }
    finish(&server, f).await;
}

#[tokio::test]
async fn padded_signed_file_key_parts_are_refused() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    for bad in ["a/.. ", "a/. ", ".. /x", "a/ ..", "a /b", "a/b "] {
        expect_invalid!(
            f,
            format!("get_signed_file {bad:?}"),
            c.get_signed_file("a", bad)
        );
    }
    finish(&server, f).await;
}

#[tokio::test]
async fn inner_spaces_still_work() {
    let (server, c) = setup().await;
    let _ = c.records("o", "a", "posts").get_one("my note").await;
    let _ = c.delete_record("o", "a", "posts", "my note").await;
    let got = paths(&server).await;
    assert_eq!(
        got,
        vec![
            "GET /api/platform/orgs/o/apps/a/records/posts/my%20note".to_string(),
            "DELETE /api/platform/orgs/o/apps/a/records/posts/my%20note".to_string(),
        ]
    );
}

#[tokio::test]
async fn non_ascii_auth_collection_reaches_products_and_packs_percent_encoded() {
    let (server, c) = setup().await;
    let _ = c.list_my_products("o", "a", "usuários").await;
    let _ = c
        .my_product_purchases("o", "a", "usuários", None, None)
        .await;
    let _ = c.list_packs("o", "a", "usuários").await;
    let _ = c.list_storage_packs("o", "a", "usuários").await;
    let got = paths(&server).await;
    let mut f = Vec::new();
    if got.len() != 4 {
        f.push(format!("expected 4 requests, got {got:?}"));
    }
    for p in &got {
        if !p.contains("/apps/a/auth/usu%C3%A1rios/me/") {
            f.push(format!("unexpected path {p}"));
        }
    }
    assert!(f.is_empty(), "{}", f.join("\n"));
}

#[tokio::test]
async fn whitespace_in_an_auth_collection_stays_refused_on_products_and_packs() {
    let (server, c) = setup().await;
    let mut f = Vec::new();
    for bad in ["my coll", "a ", " a", ".. "] {
        expect_invalid!(
            f,
            format!("list_my_products {bad:?}"),
            c.list_my_products("o", "a", bad)
        );
        expect_invalid!(
            f,
            format!("list_packs {bad:?}"),
            c.list_packs("o", "a", bad)
        );
        expect_invalid!(
            f,
            format!("list_storage_packs {bad:?}"),
            c.list_storage_packs("o", "a", bad)
        );
    }
    finish(&server, f).await;
}
