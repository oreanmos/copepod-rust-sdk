//! Error codes and helpers of the Google Play routes (google-play-subscriptions).

use super::CopepodError;

/// 409 on linking a purchase: the token is linked to someone else, or Google's account id is not the caller's.
pub const PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT_CODE: &str = "purchase_belongs_to_another_account";
/// 409 on linking a purchase: a live website subscription, or a live Google purchase this one does not replace. The purchase is never acknowledged, so Google refunds it.
pub const SUBSCRIPTION_ACTIVE_ELSEWHERE_CODE: &str = "subscription_active_elsewhere";
/// 409 on linking a purchase: charged on Google Play beside another plan and the purchase can no longer be refused; one of the two needs a refund.
pub const CHARGED_TWICE_CODE: &str = "charged_twice";
/// 422 on linking a purchase: unknown token, wrong package, unknown product, expired or cancelled before payment.
pub const PURCHASE_NOT_VALID_CODE: &str = "purchase_not_valid";
/// 422: the app's or the instance's Google Play settings are missing.
pub const GOOGLE_PLAY_NOT_CONFIGURED_CODE: &str = "google_play_not_configured";
/// 503: Google cannot be read; retry.
pub const GOOGLE_PLAY_UNAVAILABLE_CODE: &str = "google_play_unavailable";
/// 503: a rolling upgrade holds Google Play writes; retry.
pub const STORE_PURCHASES_UPGRADING_CODE: &str = "store_purchases_upgrading";
/// 409 on a website billing operation while the user has a live Google Play purchase.
pub const MANAGED_BY_GOOGLE_PLAY_CODE: &str = "managed_by_google_play";
/// 422 on a billing-settings or app write: `google_play` breaks a rule.
pub const GOOGLE_PLAY_SETTINGS_INVALID_CODE: &str = "google_play_settings_invalid";
/// 409 on a billing-settings or app write: another app uses the Android package name.
pub const GOOGLE_PLAY_PACKAGE_TAKEN_CODE: &str = "google_play_package_taken";
/// 422 on an instance settings write: `google_play_service_account` is not a usable key.
pub const GOOGLE_PLAY_SERVICE_ACCOUNT_INVALID_CODE: &str = "google_play_service_account_invalid";

impl CopepodError {
    /// Whether a website billing operation was refused because Google Play bills the plan
    /// (409 `managed_by_google_play`).
    pub fn is_managed_by_google_play(&self) -> bool {
        self.api_code() == Some(MANAGED_BY_GOOGLE_PLAY_CODE)
    }

    /// Whether Google could not be read (503 `google_play_unavailable`); retry.
    pub fn is_google_play_unavailable(&self) -> bool {
        self.api_code() == Some(GOOGLE_PLAY_UNAVAILABLE_CODE)
    }

    /// Whether the write is held during a rolling upgrade (503
    /// `store_purchases_upgrading`); retry.
    pub fn is_store_purchases_upgrading(&self) -> bool {
        self.api_code() == Some(STORE_PURCHASES_UPGRADING_CODE)
    }
}
