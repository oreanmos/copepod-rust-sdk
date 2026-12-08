//! Contract of the auth-collection identity error codes (app-token-collection S1-S3):
//! `id_taken`, `identity_conflict`, `collection_name_conflict`, `invalid_identity_resolution`
//! and `identity_resolution_stale`, plus the administrator's delete that names the collection
//! that keeps a colliding id (`?resolve_identity_conflict=keep:<collection>`).

use copepod_sdk::{
    CopepodClient, CopepodError, COLLECTION_NAME_CONFLICT_CODE, IDENTITY_CONFLICT_CODE,
    IDENTITY_RESOLUTION_STALE_CODE, ID_TAKEN_CODE, INVALID_IDENTITY_RESOLUTION_CODE,
};
use serde_json::{json, Value};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const RECORD: &str = "/api/platform/orgs/org/apps/app/records/members/r1";

fn client(server: &MockServer) -> CopepodClient {
    CopepodClient::builder()
        .base_url(server.uri())
        .token("platform-bearer")
        .auto_refresh(false)
        .build()
        .unwrap()
}

/// The server's body: `{status, code, error, message}` (plus details at the top level).
fn body(status: u16, code: &str, message: &str) -> Value {
    json!({"status": status, "code": code, "error": code, "message": message})
}

fn id_taken() -> Value {
    body(
        409,
        "id_taken",
        "This id is already used by another account of this app.",
    )
}

fn sign_in_conflict() -> Value {
    body(
        403,
        "identity_conflict",
        "This account cannot sign in until an administrator resolves a duplicate identity.",
    )
}

fn delete_conflict() -> Value {
    json!({
        "status": 409, "code": "identity_conflict", "error": "identity_conflict",
        "message": "This id exists in more than one auth collection. An administrator must delete a row with resolve_identity_conflict=keep:<collection> naming the account that stays.",
        "rows": [
            {"collection": "users", "created": "2026-01-01T00:00:00Z", "verified": false},
            {"collection": "members", "created": "2026-02-01T00:00:00Z", "verified": true},
        ],
    })
}

fn collection_name_conflict() -> Value {
    body(
        409,
        "collection_name_conflict",
        "collection 'Users' already exists in this app (names that differ only in case or punctuation are the same table)",
    )
}

fn invalid_resolution() -> Value {
    body(
        400,
        "invalid_identity_resolution",
        "resolve_identity_conflict must be keep:<auth collection>",
    )
}

fn stale_resolution() -> Value {
    body(
        409,
        "identity_resolution_stale",
        "The id is not held by both the deleted and the kept collection; nothing was deleted.",
    )
}

/// The error a `delete_record` call gets for this answer.
async fn error_for(status: u16, answer: Value) -> CopepodError {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path(RECORD))
        .respond_with(ResponseTemplate::new(status).set_body_json(answer))
        .mount(&server)
        .await;
    client(&server)
        .delete_record("org", "app", "members", "r1")
        .await
        .unwrap_err()
}

#[test]
fn the_codes_are_the_servers_strings() {
    assert_eq!(ID_TAKEN_CODE, "id_taken");
    assert_eq!(IDENTITY_CONFLICT_CODE, "identity_conflict");
    assert_eq!(COLLECTION_NAME_CONFLICT_CODE, "collection_name_conflict");
    assert_eq!(
        INVALID_IDENTITY_RESOLUTION_CODE,
        "invalid_identity_resolution"
    );
    assert_eq!(IDENTITY_RESOLUTION_STALE_CODE, "identity_resolution_stale");
}

#[tokio::test]
async fn id_taken_is_recognised_and_only_it() {
    let err = error_for(409, id_taken()).await;
    assert!(err.is_id_taken(), "{err:?}");
    assert_eq!(err.api_status(), Some(409));
    assert_eq!(err.api_code(), Some(ID_TAKEN_CODE));
    assert!(
        err.to_string().contains("already used by another account"),
        "{err}"
    );
    assert!(!err.is_identity_conflict() && !err.is_collection_name_conflict());
    assert!(!err.is_invalid_identity_resolution() && !err.is_identity_resolution_stale());
}

#[tokio::test]
async fn a_409_without_the_code_is_not_id_taken() {
    let err = error_for(
        409,
        json!({"status":409,"error":"Conflict","message":"email already registered"}),
    )
    .await;
    assert!(!err.is_id_taken(), "{err:?}");
    assert_eq!(err.api_code(), None);
}

#[tokio::test]
async fn identity_conflict_is_recognised_as_a_403_and_as_a_409() {
    let signed_in = error_for(403, sign_in_conflict()).await;
    assert!(signed_in.is_identity_conflict(), "{signed_in:?}");
    assert_eq!(signed_in.api_status(), Some(403));
    assert_eq!(signed_in.api_code(), Some(IDENTITY_CONFLICT_CODE));
    assert!(!signed_in.is_id_taken());

    let delete = error_for(409, delete_conflict()).await;
    assert!(delete.is_identity_conflict(), "{delete:?}");
    assert_eq!(delete.api_status(), Some(409));
    // The administrator's rows (collection, created, verified) stay readable.
    let rows = delete.api_details().and_then(|d| d["rows"].as_array());
    assert_eq!(rows.map(Vec::len), Some(2), "{:?}", delete.api_details());
}

#[tokio::test]
async fn other_403s_are_not_identity_conflicts() {
    let err = error_for(
        403,
        body(403, "account_suspended", "This account is suspended."),
    )
    .await;
    assert!(!err.is_identity_conflict(), "{err:?}");
}

#[tokio::test]
async fn collection_name_conflict_is_recognised() {
    let err = error_for(409, collection_name_conflict()).await;
    assert!(err.is_collection_name_conflict(), "{err:?}");
    assert_eq!(err.api_code(), Some(COLLECTION_NAME_CONFLICT_CODE));
    assert!(!err.is_id_taken() && !err.is_identity_conflict());
}

#[tokio::test]
async fn the_two_resolution_refusals_are_told_apart() {
    let invalid = error_for(400, invalid_resolution()).await;
    assert!(invalid.is_invalid_identity_resolution(), "{invalid:?}");
    assert_eq!(invalid.api_code(), Some(INVALID_IDENTITY_RESOLUTION_CODE));
    assert!(!invalid.is_identity_resolution_stale() && !invalid.is_identity_conflict());

    let stale = error_for(409, stale_resolution()).await;
    assert!(stale.is_identity_resolution_stale(), "{stale:?}");
    assert_eq!(stale.api_code(), Some(IDENTITY_RESOLUTION_STALE_CODE));
    assert!(!stale.is_invalid_identity_resolution() && !stale.is_identity_conflict());
}

// ------------------------------------------------ the resolving delete

#[tokio::test]
async fn the_resolving_delete_sends_the_kept_collection_in_the_query() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path(RECORD))
        .and(query_param("resolve_identity_conflict", "keep:users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"deleted": true})))
        .expect(1)
        .mount(&server)
        .await;
    client(&server)
        .delete_record_resolving_identity_conflict("org", "app", "members", "r1", "users")
        .await
        .unwrap();

    let requests = server.received_requests().await.unwrap();
    assert_eq!(
        requests[0].url.query(),
        Some("resolve_identity_conflict=keep%3Ausers"),
        "the value is query-encoded"
    );
}

#[tokio::test]
async fn the_plain_delete_sends_no_resolution() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path(RECORD))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"deleted": true})))
        .mount(&server)
        .await;
    client(&server)
        .delete_record("org", "app", "members", "r1")
        .await
        .unwrap();
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests[0].url.query(), None);
}

#[tokio::test]
async fn the_resolving_delete_surfaces_the_servers_refusals() {
    for (status, answer, check) in [
        (
            409,
            delete_conflict(),
            CopepodError::is_identity_conflict as fn(&CopepodError) -> bool,
        ),
        (
            400,
            invalid_resolution(),
            CopepodError::is_invalid_identity_resolution,
        ),
        (
            409,
            stale_resolution(),
            CopepodError::is_identity_resolution_stale,
        ),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path(RECORD))
            .respond_with(ResponseTemplate::new(status).set_body_json(answer))
            .mount(&server)
            .await;
        let err = client(&server)
            .delete_record_resolving_identity_conflict("org", "app", "members", "r1", "users")
            .await
            .unwrap_err();
        assert!(check(&err), "{err:?}");
    }
}

#[tokio::test]
async fn the_resolving_delete_refuses_a_bad_collection_before_any_request() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let c = client(&server);
    for keep in ["", "..", "a/b", "a?b", "us%65rs", " users"] {
        let err = c
            .delete_record_resolving_identity_conflict("org", "app", "members", "r1", keep)
            .await
            .unwrap_err();
        assert!(
            matches!(err, CopepodError::InvalidArgument(_)),
            "{keep}: {err:?}"
        );
        assert!(
            !err.to_string().contains("not implemented"),
            "{keep}: refused for the wrong reason: {err}"
        );
    }
    for bad in ["", "..", "a/b"] {
        let err = c
            .delete_record_resolving_identity_conflict("org", "app", bad, "r1", "users")
            .await
            .unwrap_err();
        assert!(
            matches!(err, CopepodError::InvalidArgument(_)),
            "{bad}: {err:?}"
        );
        assert!(!err.to_string().contains("not implemented"), "{bad}: {err}");
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}
