use copepod_sdk::{
    CopepodError, MEDIA_BUSY_CODE, MEDIA_PROCESSING_FAILED_CODE, MEDIA_TOO_LARGE_CODE,
    UNSUPPORTED_MEDIA_TYPE_CODE,
};

fn api(status: u16, code: Option<&str>) -> CopepodError {
    CopepodError::Api {
        status,
        code: code.map(String::from),
        message: "m".into(),
    }
}

#[test]
fn constants_match_the_wire_codes() {
    assert_eq!(UNSUPPORTED_MEDIA_TYPE_CODE, "unsupported_media_type");
    assert_eq!(MEDIA_TOO_LARGE_CODE, "media_too_large");
    assert_eq!(MEDIA_PROCESSING_FAILED_CODE, "media_processing_failed");
    assert_eq!(MEDIA_BUSY_CODE, "media_busy");
}

#[test]
fn rejection_code_for_each_media_code_and_status() {
    for (s, c) in [
        (415, UNSUPPORTED_MEDIA_TYPE_CODE),
        (422, MEDIA_TOO_LARGE_CODE),
        (422, MEDIA_PROCESSING_FAILED_CODE),
        (503, MEDIA_BUSY_CODE),
    ] {
        assert_eq!(api(s, Some(c)).media_rejection_code(), Some(c));
    }
}

#[test]
fn rejection_code_ignores_other_codes_statuses_and_variants() {
    assert_eq!(
        api(422, Some("storage_quota_exceeded")).media_rejection_code(),
        None
    );
    assert_eq!(
        api(503, Some("raft_leader_unavailable")).media_rejection_code(),
        None
    );
    assert_eq!(api(422, None).media_rejection_code(), None);
    // Right code, status outside 415/422/503.
    assert_eq!(
        api(400, Some(MEDIA_TOO_LARGE_CODE)).media_rejection_code(),
        None
    );
    assert_eq!(api(500, Some(MEDIA_BUSY_CODE)).media_rejection_code(), None);
    assert_eq!(CopepodError::Auth("x".into()).media_rejection_code(), None);
}

#[test]
fn is_media_busy_only_for_503_media_busy() {
    assert!(api(503, Some(MEDIA_BUSY_CODE)).is_media_busy());
    assert!(!api(422, Some(MEDIA_BUSY_CODE)).is_media_busy());
    assert!(!api(503, Some(MEDIA_TOO_LARGE_CODE)).is_media_busy());
    assert!(!api(503, None).is_media_busy());
    assert!(!CopepodError::InvalidArgument("x".into()).is_media_busy());
}
