//! Content error codes and their details (copepod reference.md §11).

use copepod_sdk::error::*;
use copepod_sdk::{CopepodClient, CopepodError};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TYPES: &str = "/api/platform/orgs/o1/apps/a1/content/types";

async fn error_for(status: u16, code: &str, details: Value) -> CopepodError {
    let server = MockServer::start().await;
    let mut body = json!({ "status": status, "code": code, "error": code, "message": "m" });
    if !details.is_null() {
        body["details"] = details;
    }
    Mock::given(method("GET"))
        .and(path(TYPES))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(&server)
        .await;
    let client = CopepodClient::builder()
        .base_url(server.uri())
        .api_key("k")
        .auto_refresh(false)
        .build()
        .unwrap();
    client.list_content_types("o1", "a1").await.unwrap_err()
}

type Helper = fn(&CopepodError) -> bool;

/// Every code of reference §11: (status, constant, wire value, helper).
fn codes() -> Vec<(u16, &'static str, &'static str, Helper)> {
    macro_rules! row {
        ($status:literal, $constant:ident, $wire:literal, $helper:ident) => {
            ($status, $constant, $wire, CopepodError::$helper as Helper)
        };
    }
    vec![
        row!(
            400,
            CONTENT_BAD_QUERY_CODE,
            "content_bad_query",
            is_content_bad_query
        ),
        row!(
            400,
            CONTENT_BAD_TYPE_CODE,
            "content_bad_type",
            is_content_bad_type
        ),
        row!(
            400,
            CONTENT_BAD_SETTINGS_CODE,
            "content_bad_settings",
            is_content_bad_settings
        ),
        row!(
            401,
            CONTENT_PREVIEW_INVALID_CODE,
            "content_preview_invalid",
            is_content_preview_invalid
        ),
        row!(
            404,
            CONTENT_NOT_FOUND_CODE,
            "content_not_found",
            is_content_not_found
        ),
        row!(
            404,
            CONTENT_TYPE_NOT_FOUND_CODE,
            "content_type_not_found",
            is_content_type_not_found
        ),
        row!(
            404,
            CONTENT_ENTRY_NOT_FOUND_CODE,
            "content_entry_not_found",
            is_content_entry_not_found
        ),
        row!(
            404,
            CONTENT_MEDIA_NOT_FOUND_CODE,
            "content_media_not_found",
            is_content_media_not_found
        ),
        row!(
            409,
            CONTENT_REVISION_CONFLICT_CODE,
            "content_revision_conflict",
            is_content_revision_conflict
        ),
        row!(
            409,
            CONTENT_SCHEDULED_CODE,
            "content_scheduled",
            is_content_scheduled
        ),
        row!(
            409,
            CONTENT_SLUG_TAKEN_CODE,
            "content_slug_taken",
            is_content_slug_taken
        ),
        row!(
            409,
            CONTENT_NOTHING_TO_PUBLISH_CODE,
            "content_nothing_to_publish",
            is_content_nothing_to_publish
        ),
        row!(
            409,
            CONTENT_NEVER_PUBLISHED_CODE,
            "content_never_published",
            is_content_never_published
        ),
        row!(
            409,
            CONTENT_ENTRY_LIVE_CODE,
            "content_entry_live",
            is_content_entry_live
        ),
        row!(
            409,
            CONTENT_SINGLE_EXISTS_CODE,
            "content_single_exists",
            is_content_single_exists
        ),
        row!(
            409,
            CONTENT_TYPE_IN_USE_CODE,
            "content_type_in_use",
            is_content_type_in_use
        ),
        row!(
            409,
            CONTENT_TYPE_DESTRUCTIVE_CODE,
            "content_type_destructive",
            is_content_type_destructive
        ),
        row!(
            409,
            CONTENT_TYPE_MANAGED_BY_CODE_CODE,
            "content_type_managed_by_code",
            is_content_type_managed_by_code
        ),
        row!(
            409,
            CONTENT_MANAGED_CODE,
            "content_managed",
            is_content_managed
        ),
        row!(
            409,
            CONTENT_MEDIA_IN_USE_CODE,
            "content_media_in_use",
            is_content_media_in_use
        ),
        row!(
            409,
            CONTENT_NO_SITE_URL_CODE,
            "content_no_site_url",
            is_content_no_site_url
        ),
        row!(
            413,
            CONTENT_TOO_LARGE_CODE,
            "content_too_large",
            is_content_too_large
        ),
        row!(
            415,
            CONTENT_MEDIA_TYPE_CODE,
            "content_media_type",
            is_content_media_type
        ),
        row!(
            422,
            CONTENT_INVALID_CODE,
            "content_invalid",
            is_content_invalid
        ),
        row!(
            400,
            CONTENT_INVITE_INVALID_CODE,
            "content_invite_invalid",
            is_content_invite_invalid
        ),
        row!(
            403,
            CONTENT_INVITE_WRONG_ACCOUNT_CODE,
            "content_invite_wrong_account",
            is_content_invite_wrong_account
        ),
        row!(
            409,
            CONTENT_MEMBER_EXISTS_CODE,
            "content_member_exists",
            is_content_member_exists
        ),
        row!(
            409,
            CONTENT_NOT_IN_REVIEW_CODE,
            "content_not_in_review",
            is_content_not_in_review
        ),
        row!(
            409,
            CONTENT_NEEDS_REVIEW_CODE,
            "content_needs_review",
            is_content_needs_review
        ),
        row!(
            503,
            CONTENT_UPGRADING_CODE,
            "content_upgrading",
            is_content_upgrading
        ),
    ]
}

#[tokio::test]
async fn every_content_code_has_a_constant_a_helper_and_keeps_its_inner_details() {
    let all = codes();
    assert_eq!(all.len(), 30);
    for (status, constant, wire, helper) in &all {
        assert_eq!(constant, wire);
        let err = error_for(*status, wire, json!({ "marker": wire })).await;
        assert!(helper(&err), "{wire}: {err:?}");
        assert_eq!(err.api_status(), Some(*status), "{wire}");
        assert_eq!(
            err.api_details(),
            Some(&json!({ "marker": wire })),
            "{wire}"
        );
        let others = all.iter().filter(|(_, _, w, h)| w != wire && h(&err));
        assert_eq!(others.count(), 0, "{wire} matches another helper");
    }
}

#[tokio::test]
async fn content_bad_query_keeps_the_inner_details() {
    let err = error_for(400, "content_bad_query", json!({ "parameter": "sort" })).await;

    assert!(err.is_content_bad_query());
    assert_eq!(err.api_status(), Some(400));
    assert_eq!(err.api_details().unwrap()["parameter"], "sort");
}

#[tokio::test]
async fn a_content_error_without_details_stays_a_plain_api_error() {
    let err = error_for(404, "content_not_found", Value::Null).await;

    assert!(matches!(err, CopepodError::Api { .. }), "{err:?}");
    assert!(err.is_content_not_found());
}

#[tokio::test]
async fn content_rejected_decodes_as_before() {
    let err = error_for(422, "content_rejected", json!({ "x": 1 })).await;

    assert!(matches!(err, CopepodError::Api { .. }), "{err:?}");
    assert!(err.is_content_rejected());
}

#[tokio::test]
async fn content_problems_reads_invalid_and_bad_type() {
    let problems = json!({ "problems": [
        { "field": "gallery.2.alt", "code": "required", "message": "Alt is required." } ] });
    for (status, code) in [(422, "content_invalid"), (400, "content_bad_type")] {
        let err = error_for(status, code, problems.clone()).await;
        let found = err.content_problems().unwrap();
        assert_eq!(found[0].field, "gallery.2.alt");
        assert_eq!(found[0].code, "required");
    }
    let other = error_for(409, "content_managed", problems).await;
    assert!(other.content_problems().is_none());
}

#[tokio::test]
async fn revision_conflict_details_name_who_saved_first() {
    let details =
        json!({ "rev": 15, "updated": "2026-12-14T16:22:00Z", "updated_by_name": "Carlo" });
    let err = error_for(409, "content_revision_conflict", details.clone()).await;

    let who = err.content_revision_conflict_details().unwrap();

    assert_eq!(who.rev, 15);
    assert_eq!(who.updated_by_name, "Carlo");
    assert_eq!(who.updated.to_rfc3339(), "2026-12-14T16:22:00+00:00");
    let other = error_for(409, "content_managed", details).await;
    assert!(other.content_revision_conflict_details().is_none());
}

#[tokio::test]
async fn type_changes_reads_a_destructive_refusal() {
    let details = json!({ "changes": [
        { "kind": "remove_field", "field": "cover", "detail": "Cover is removed." },
        { "kind": "change_setting", "field": null, "detail": "The label changes." } ] });
    let err = error_for(409, "content_type_destructive", details.clone()).await;

    let changes = err.content_type_changes().unwrap();

    assert_eq!(changes[0].kind, "remove_field");
    assert_eq!(changes[0].field.as_deref(), Some("cover"));
    assert!(changes[1].field.is_none());
    let other = error_for(409, "content_managed", details).await;
    assert!(other.content_type_changes().is_none());
}
