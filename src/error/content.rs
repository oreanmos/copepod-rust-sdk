//! Error codes and helpers of the content-management routes (copepod reference.md §11).
//! A missing scope or a caller who is not an organisation admin is the plain 403 `forbidden`.

use super::CopepodError;
use crate::models::{ContentProblem, ContentRevisionConflict, ContentTypeChange};

/// 400: `filter`, `sort`, `fields` or `expand` names an unknown field, or a query value or `Idempotency-Key` is refused; `details.parameter` names it.
pub const CONTENT_BAD_QUERY_CODE: &str = "content_bad_query";
/// 400 on a type write: the definition breaks a rule; `details.problems` lists them.
pub const CONTENT_BAD_TYPE_CODE: &str = "content_bad_type";
/// 400 on a settings write: a value breaks a rule; `details.field` names the setting. 409 on a webhook test without a webhook.
pub const CONTENT_BAD_SETTINGS_CODE: &str = "content_bad_settings";
/// 401 on delivery: the `X-Content-Preview` token is altered, expired, for another app, or the caller may not preview.
pub const CONTENT_PREVIEW_INVALID_CODE: &str = "content_preview_invalid";
/// 404 on delivery: nothing visible to this caller.
pub const CONTENT_NOT_FOUND_CODE: &str = "content_not_found";
/// 404 on an admin route: unknown content type.
pub const CONTENT_TYPE_NOT_FOUND_CODE: &str = "content_type_not_found";
/// 404 on an admin route: unknown entry, or unknown version of an entry.
pub const CONTENT_ENTRY_NOT_FOUND_CODE: &str = "content_entry_not_found";
/// 404 on an admin route: unknown media.
pub const CONTENT_MEDIA_NOT_FOUND_CODE: &str = "content_media_not_found";
/// 409 on a write with a stale `rev`; see [`CopepodError::content_revision_conflict_details`].
pub const CONTENT_REVISION_CONFLICT_CODE: &str = "content_revision_conflict";
/// 409 on changing an entry that has a schedule; `details` has `action` and `at`.
pub const CONTENT_SCHEDULED_CODE: &str = "content_scheduled";
/// 409 on publish: another entry has the slug; `details` has `slug` and `entry_id`.
pub const CONTENT_SLUG_TAKEN_CODE: &str = "content_slug_taken";
/// 409 on publishing a live entry that has no draft.
pub const CONTENT_NOTHING_TO_PUBLISH_CODE: &str = "content_nothing_to_publish";
/// 409 on discarding the draft of a never-published entry (delete it instead).
pub const CONTENT_NEVER_PUBLISHED_CODE: &str = "content_never_published";
/// 409 on deleting a live entry (take it down first).
pub const CONTENT_ENTRY_LIVE_CODE: &str = "content_entry_live";
/// 409 on creating a second entry of a single page.
pub const CONTENT_SINGLE_EXISTS_CODE: &str = "content_single_exists";
/// 409 on deleting a type that has entries; `details.entries` counts them.
pub const CONTENT_TYPE_IN_USE_CODE: &str = "content_type_in_use";
/// 409 on a type write that would empty values without `allow_destructive`; see [`CopepodError::content_type_changes`].
pub const CONTENT_TYPE_DESTRUCTIVE_CODE: &str = "content_type_destructive";
/// 409 on a dashboard-style write of a type that is defined in code.
pub const CONTENT_TYPE_MANAGED_BY_CODE_CODE: &str = "content_type_managed_by_code";
/// 409 on a records, import or collection route that touches a content collection.
pub const CONTENT_MANAGED_CODE: &str = "content_managed";
/// 409 on deleting media that entries use; `details.used_in` lists them.
pub const CONTENT_MEDIA_IN_USE_CODE: &str = "content_media_in_use";
/// 409 on a preview token when no website address is set.
pub const CONTENT_NO_SITE_URL_CODE: &str = "content_no_site_url";
/// 413: a draft over 1 MB or a media file over 25 MB; `details.limit`.
pub const CONTENT_TOO_LARGE_CODE: &str = "content_too_large";
/// 415: the file type is not allowed; `details.mime`.
pub const CONTENT_MEDIA_TYPE_CODE: &str = "content_media_type";
/// 422 on publish or schedule: the entry has problems; see [`CopepodError::content_problems`].
pub const CONTENT_INVALID_CODE: &str = "content_invalid";
/// 400 on accepting an invitation: the token is unknown, already used, cancelled or expired.
pub const CONTENT_INVITE_INVALID_CODE: &str = "content_invite_invalid";
/// 403 on accepting an invitation: it is for another email address than the signed-in account.
pub const CONTENT_INVITE_WRONG_ACCOUNT_CODE: &str = "content_invite_wrong_account";
/// 409 on inviting a person who can already write for the app.
pub const CONTENT_MEMBER_EXISTS_CODE: &str = "content_member_exists";
/// 409 on sending back an entry nobody submitted.
pub const CONTENT_NOT_IN_REVIEW_CODE: &str = "content_not_in_review";
/// 409 on a publisher publishing an entry whose type asks for review and which no writer submitted.
pub const CONTENT_NEEDS_REVIEW_CODE: &str = "content_needs_review";
/// 503: the cluster is in the middle of an upgrade; retry later.
pub const CONTENT_UPGRADING_CODE: &str = "content_upgrading";

/// Every content-management code. Their bodies carry a `details` object (reference §11).
/// A list, not a `content_` prefix test: `content_rejected` belongs to trust and safety.
pub(crate) const CONTENT_DETAIL_CODES: &[&str] = &[
    CONTENT_BAD_QUERY_CODE,
    CONTENT_BAD_TYPE_CODE,
    CONTENT_BAD_SETTINGS_CODE,
    CONTENT_PREVIEW_INVALID_CODE,
    CONTENT_NOT_FOUND_CODE,
    CONTENT_TYPE_NOT_FOUND_CODE,
    CONTENT_ENTRY_NOT_FOUND_CODE,
    CONTENT_MEDIA_NOT_FOUND_CODE,
    CONTENT_REVISION_CONFLICT_CODE,
    CONTENT_SCHEDULED_CODE,
    CONTENT_SLUG_TAKEN_CODE,
    CONTENT_NOTHING_TO_PUBLISH_CODE,
    CONTENT_NEVER_PUBLISHED_CODE,
    CONTENT_ENTRY_LIVE_CODE,
    CONTENT_SINGLE_EXISTS_CODE,
    CONTENT_TYPE_IN_USE_CODE,
    CONTENT_TYPE_DESTRUCTIVE_CODE,
    CONTENT_TYPE_MANAGED_BY_CODE_CODE,
    CONTENT_MANAGED_CODE,
    CONTENT_MEDIA_IN_USE_CODE,
    CONTENT_NO_SITE_URL_CODE,
    CONTENT_TOO_LARGE_CODE,
    CONTENT_MEDIA_TYPE_CODE,
    CONTENT_INVALID_CODE,
    CONTENT_INVITE_INVALID_CODE,
    CONTENT_INVITE_WRONG_ACCOUNT_CODE,
    CONTENT_MEMBER_EXISTS_CODE,
    CONTENT_NOT_IN_REVIEW_CODE,
    CONTENT_NEEDS_REVIEW_CODE,
    CONTENT_UPGRADING_CODE,
];

impl CopepodError {
    /// Whether this is the server's 400 `content_bad_query`.
    pub fn is_content_bad_query(&self) -> bool {
        self.api_code() == Some(CONTENT_BAD_QUERY_CODE)
    }

    /// Whether this is the server's 400 `content_bad_type`.
    pub fn is_content_bad_type(&self) -> bool {
        self.api_code() == Some(CONTENT_BAD_TYPE_CODE)
    }

    /// Whether this is the server's `content_bad_settings`.
    pub fn is_content_bad_settings(&self) -> bool {
        self.api_code() == Some(CONTENT_BAD_SETTINGS_CODE)
    }

    /// Whether this is the server's 401 `content_preview_invalid`.
    pub fn is_content_preview_invalid(&self) -> bool {
        self.api_code() == Some(CONTENT_PREVIEW_INVALID_CODE)
    }

    /// Whether this is the server's 404 `content_not_found`.
    pub fn is_content_not_found(&self) -> bool {
        self.api_code() == Some(CONTENT_NOT_FOUND_CODE)
    }

    /// Whether this is the server's 404 `content_type_not_found`.
    pub fn is_content_type_not_found(&self) -> bool {
        self.api_code() == Some(CONTENT_TYPE_NOT_FOUND_CODE)
    }

    /// Whether this is the server's 404 `content_entry_not_found`.
    pub fn is_content_entry_not_found(&self) -> bool {
        self.api_code() == Some(CONTENT_ENTRY_NOT_FOUND_CODE)
    }

    /// Whether this is the server's 404 `content_media_not_found`.
    pub fn is_content_media_not_found(&self) -> bool {
        self.api_code() == Some(CONTENT_MEDIA_NOT_FOUND_CODE)
    }

    /// Whether this is the server's 409 `content_revision_conflict`.
    pub fn is_content_revision_conflict(&self) -> bool {
        self.api_code() == Some(CONTENT_REVISION_CONFLICT_CODE)
    }

    /// Whether this is the server's 409 `content_scheduled`.
    pub fn is_content_scheduled(&self) -> bool {
        self.api_code() == Some(CONTENT_SCHEDULED_CODE)
    }

    /// Whether this is the server's 409 `content_slug_taken`.
    pub fn is_content_slug_taken(&self) -> bool {
        self.api_code() == Some(CONTENT_SLUG_TAKEN_CODE)
    }

    /// Whether this is the server's 409 `content_nothing_to_publish`.
    pub fn is_content_nothing_to_publish(&self) -> bool {
        self.api_code() == Some(CONTENT_NOTHING_TO_PUBLISH_CODE)
    }

    /// Whether this is the server's 409 `content_never_published`.
    pub fn is_content_never_published(&self) -> bool {
        self.api_code() == Some(CONTENT_NEVER_PUBLISHED_CODE)
    }

    /// Whether this is the server's 409 `content_entry_live`.
    pub fn is_content_entry_live(&self) -> bool {
        self.api_code() == Some(CONTENT_ENTRY_LIVE_CODE)
    }

    /// Whether this is the server's 409 `content_single_exists`.
    pub fn is_content_single_exists(&self) -> bool {
        self.api_code() == Some(CONTENT_SINGLE_EXISTS_CODE)
    }

    /// Whether this is the server's 409 `content_type_in_use`.
    pub fn is_content_type_in_use(&self) -> bool {
        self.api_code() == Some(CONTENT_TYPE_IN_USE_CODE)
    }

    /// Whether this is the server's 409 `content_type_destructive`.
    pub fn is_content_type_destructive(&self) -> bool {
        self.api_code() == Some(CONTENT_TYPE_DESTRUCTIVE_CODE)
    }

    /// Whether this is the server's 409 `content_type_managed_by_code`.
    pub fn is_content_type_managed_by_code(&self) -> bool {
        self.api_code() == Some(CONTENT_TYPE_MANAGED_BY_CODE_CODE)
    }

    /// Whether this is the server's 409 `content_managed`.
    pub fn is_content_managed(&self) -> bool {
        self.api_code() == Some(CONTENT_MANAGED_CODE)
    }

    /// Whether this is the server's 409 `content_media_in_use`.
    pub fn is_content_media_in_use(&self) -> bool {
        self.api_code() == Some(CONTENT_MEDIA_IN_USE_CODE)
    }

    /// Whether this is the server's 409 `content_no_site_url`.
    pub fn is_content_no_site_url(&self) -> bool {
        self.api_code() == Some(CONTENT_NO_SITE_URL_CODE)
    }

    /// Whether this is the server's 413 `content_too_large`.
    pub fn is_content_too_large(&self) -> bool {
        self.api_code() == Some(CONTENT_TOO_LARGE_CODE)
    }

    /// Whether this is the server's 415 `content_media_type`.
    pub fn is_content_media_type(&self) -> bool {
        self.api_code() == Some(CONTENT_MEDIA_TYPE_CODE)
    }

    /// Whether this is the server's 422 `content_invalid`.
    pub fn is_content_invalid(&self) -> bool {
        self.api_code() == Some(CONTENT_INVALID_CODE)
    }

    /// Whether this is the server's 503 `content_upgrading`.
    pub fn is_content_upgrading(&self) -> bool {
        self.api_code() == Some(CONTENT_UPGRADING_CODE)
    }

    /// Whether this is the server's 400 `content_invite_invalid`.
    pub fn is_content_invite_invalid(&self) -> bool {
        self.api_code() == Some(CONTENT_INVITE_INVALID_CODE)
    }

    /// Whether this is the server's 403 `content_invite_wrong_account`.
    pub fn is_content_invite_wrong_account(&self) -> bool {
        self.api_code() == Some(CONTENT_INVITE_WRONG_ACCOUNT_CODE)
    }

    /// Whether this is the server's 409 `content_member_exists`.
    pub fn is_content_member_exists(&self) -> bool {
        self.api_code() == Some(CONTENT_MEMBER_EXISTS_CODE)
    }

    /// Whether this is the server's 409 `content_not_in_review`.
    pub fn is_content_not_in_review(&self) -> bool {
        self.api_code() == Some(CONTENT_NOT_IN_REVIEW_CODE)
    }

    /// Whether this is the server's 409 `content_needs_review`.
    pub fn is_content_needs_review(&self) -> bool {
        self.api_code() == Some(CONTENT_NEEDS_REVIEW_CODE)
    }

    /// The problems of a 422 `content_invalid` or a 400 `content_bad_type`; `None` otherwise.
    pub fn content_problems(&self) -> Option<Vec<ContentProblem>> {
        if !self.is_content_invalid() && !self.is_content_bad_type() {
            return None;
        }
        serde_json::from_value(self.api_details()?.get("problems")?.clone()).ok()
    }

    /// Who saved first, for a 409 `content_revision_conflict`.
    pub fn content_revision_conflict_details(&self) -> Option<ContentRevisionConflict> {
        if !self.is_content_revision_conflict() {
            return None;
        }
        serde_json::from_value(self.api_details()?.clone()).ok()
    }

    /// The changes a 409 `content_type_destructive` refused.
    pub fn content_type_changes(&self) -> Option<Vec<ContentTypeChange>> {
        if !self.is_content_type_destructive() {
            return None;
        }
        serde_json::from_value(self.api_details()?.get("changes")?.clone()).ok()
    }
}
