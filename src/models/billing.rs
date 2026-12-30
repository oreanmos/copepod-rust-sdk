use super::audience::MarketingConsent;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::billing_self_service::{AppBillingSignupPolicy, BillingEvidence};

/// The billing status of an organisation: its plan, and what the plan allows.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    /// Empty: the server does not send it.
    #[serde(default)]
    pub id: String,
    /// Empty: the server does not send it.
    #[serde(default)]
    pub org_id: String,
    /// The plan's slug, `free` without a subscription. `plan` on the wire.
    #[serde(alias = "plan")]
    pub plan_id: String,
    pub status: String,
    #[serde(default)]
    pub entitlements: Vec<SubscriptionEntitlement>,
    #[serde(default)]
    pub current_period_end: Option<DateTime<Utc>>,
    /// The Unix epoch: the server does not send it.
    #[serde(default)]
    pub created: DateTime<Utc>,
    /// As [`Subscription::created`].
    #[serde(default)]
    pub updated: DateTime<Utc>,
}

/// One thing an organisation's plan allows.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscriptionEntitlement {
    pub feature_key: String,
    pub limit_value: String,
}

/// Body of [`crate::CopepodClient::create_checkout_idempotent`]. The price must be the active plan's.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrgCheckoutRequest {
    /// The plan's slug.
    pub plan: String,
    /// The plan's monthly price, in cents.
    pub amount_cents: i64,
    /// Three-letter ISO code, as the plan has it.
    pub currency: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redirect_url: Option<String>,
}

/// An older checkout body. The server refuses it with 422; send [`OrgCheckoutRequest`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckoutRequest {
    pub plan_id: String,
    #[serde(default)]
    pub success_url: Option<String>,
    #[serde(default)]
    pub cancel_url: Option<String>,
}

/// A checkout session returned by the API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckoutSession {
    /// The payment's id. `payment_id` on the wire.
    #[serde(alias = "payment_id")]
    pub id: String,
    /// Where to send the customer. `checkout_url` on the wire.
    #[serde(alias = "checkout_url")]
    pub url: String,
}

/// A billing plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub price: Option<f64>,
    #[serde(default)]
    pub interval: Option<String>,
    #[serde(default)]
    pub slug: Option<String>,
    /// In cents.
    #[serde(default)]
    pub price_monthly: Option<i64>,
    /// In cents.
    #[serde(default)]
    pub price_yearly: Option<i64>,
    #[serde(default)]
    pub currency: Option<String>,
    /// Free-form JSON: an object of settings, or a list of feature names.
    #[serde(default)]
    pub features: serde_json::Value,
    #[serde(default)]
    pub limits: serde_json::Value,
    #[serde(default)]
    pub active: Option<bool>,
    #[serde(default)]
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppBillingCatalog {
    pub plans: Vec<AppBillingPlan>,
    pub addons: Vec<AppBillingAddon>,
    #[serde(default)]
    pub discounts: Vec<AppBillingDiscount>,
    /// Public signup policy; absent on servers that predate it.
    #[serde(default)]
    pub signup: Option<AppBillingSignupPolicy>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppBillingPlan {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub price_monthly: i64,
    #[serde(default)]
    pub price_yearly: Option<i64>,
    pub currency: String,
    #[serde(default)]
    pub features: serde_json::Value,
    #[serde(default)]
    pub included_addons: Vec<String>,
    pub active: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppBillingAddon {
    pub feature_key: String,
    pub display_name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub price_cents: i64,
    pub currency: String,
    #[serde(default)]
    pub included_in_plans: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppBillingDiscount {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub code: Option<String>,
    pub auto_apply: bool,
    #[serde(default)]
    pub show_on_pricing: bool,
    pub discount_type: String,
    pub discount_value: i64,
    pub duration_cycles: i32,
    #[serde(default)]
    pub applies_to_plan_slugs: Vec<String>,
    #[serde(default)]
    pub starts_at: Option<String>,
    #[serde(default)]
    pub ends_at: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BillingIntentCreate {
    pub email: String,
    pub plan_slug: String,
    #[serde(default)]
    pub addon_keys: Vec<String>,
    #[serde(default)]
    pub promo_code: Option<String>,
    #[serde(default)]
    pub success_url: Option<String>,
    #[serde(default)]
    pub cancel_url: Option<String>,
    #[serde(default)]
    pub collection: Option<String>,
    /// Recurring interval, `month` or `year`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billing_interval: Option<String>,
    /// ISO 3166-1 alpha-2 billing country.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billing_country: Option<String>,
    /// Optional country evidence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<BillingEvidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillingIntentCheckoutRequest {
    #[serde(default)]
    pub redirect_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillingIntentResponse {
    pub id: String,
    pub org_id: String,
    pub app_id: String,
    pub email: String,
    pub plan_slug: String,
    pub addon_keys: Vec<String>,
    pub amount_cents: i64,
    #[serde(default)]
    pub base_recurring_amount_cents: i64,
    #[serde(default)]
    pub discount_amount_cents: i64,
    #[serde(default)]
    pub recurring_amount_cents: i64,
    pub currency: String,
    pub status: String,
    #[serde(default)]
    pub checkout_url: Option<String>,
    #[serde(default)]
    pub mollie_customer_id: Option<String>,
    #[serde(default)]
    pub mollie_subscription_id: Option<String>,
    #[serde(default)]
    pub trial_duration_days: Option<i32>,
    #[serde(default)]
    pub trial_ends_at: Option<String>,
    #[serde(default)]
    pub first_charge_at: Option<String>,
    #[serde(default)]
    pub discount_campaign_id: Option<String>,
    #[serde(default)]
    pub discount_code: Option<String>,
    #[serde(default)]
    pub expires_at: Option<String>,
    /// Recurring interval selected for the intent, when the server reports it.
    #[serde(default)]
    pub billing_interval: Option<String>,
    pub created: String,
    pub updated: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillingIntentCheckoutResponse {
    pub intent_id: String,
    #[serde(default)]
    pub payment_id: Option<String>,
    #[serde(default)]
    pub checkout_url: Option<String>,
    pub status: String,
}

/// Body for registering an app user against a billing intent.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RegisterWithBillingIntentRequest {
    pub billing_intent_id: String,
    pub email: String,
    pub password: String,
    #[serde(default)]
    pub name: Option<String>,
    /// Marketing opt-in recorded with the account; omitted from the JSON when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marketing_consent: Option<MarketingConsent>,
    /// First-touch attribution recorded with the account; omitted from the JSON when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acquisition: Option<super::audience::LeadAcquisition>,
}

/// An app's billing signup and trial settings: the answer to the settings GET.
///
/// It also works as a PUT body, but then it re-sends every older field as read (for example
/// `trial_plan_slug: None` clears the stored plan slug, and `Some(stored)` identity values are
/// validated again by the server). To change one setting, send an [`AppBillingSettingsUpdate`]
/// instead: it only carries the keys you set.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppBillingSettings {
    #[serde(default)]
    pub registration_requires_billing: bool,
    #[serde(default)]
    pub trial_authorization_amount_cents: i64,
    #[serde(default)]
    pub trial_grace_days: i32,
    #[serde(default)]
    pub allowed_billing_countries: Vec<String>,
    /// Defaults to `true` (card required) when the server omits it.
    #[serde(default = "default_true")]
    pub trial_requires_payment_method: bool,
    #[serde(default)]
    pub trial_plan_slug: Option<String>,
    /// Name shown on payment descriptions. `None` is omitted from a PUT, so the server keeps
    /// the stored value. An empty or whitespace-only `Some` clears it on the server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statement_name: Option<String>,
    /// Page the buyer returns to after sign-up checkout. `None` is omitted from a PUT, so the
    /// server keeps the stored value. An empty or whitespace-only `Some` clears it on the server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signup_return_url: Option<String>,
    /// Mollie profile the app sells under. `None` is omitted from a PUT, so the server keeps
    /// the stored value. An empty or whitespace-only `Some` clears it on the server.
    ///
    /// A server without Mollie profile support drops this key silently (the PUT still answers
    /// 200), so check the value in the returned settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mollie_profile_id: Option<String>,
    /// Google Play package and products. `None` until a platform admin sets
    /// them, and omitted from a PUT, so the server keeps the stored value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub google_play: Option<GooglePlayAppSettings>,
}

/// The Android package an app sells under and the Play products that map to its
/// plans (`google_play` in the billing settings).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GooglePlayAppSettings {
    /// Android application id. Only a platform admin may set or change it.
    /// `None` is omitted from a write, so the server keeps the app's package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_name: Option<String>,
    /// At most 50. A write replaces the whole list.
    #[serde(default)]
    pub products: Vec<GooglePlayProduct>,
}

/// One Play Console product and base plan, and the plan it buys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GooglePlayProduct {
    pub product_id: String,
    pub base_plan_id: String,
    pub plan_slug: String,
    /// `month` or `year`.
    pub billing_interval: String,
}

fn default_true() -> bool {
    true
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::AppBillingSettings {}
    impl Sealed for super::AppBillingSettingsUpdate {}
}

/// A body accepted by `update_app_billing_settings`: [`AppBillingSettingsUpdate`] (recommended)
/// or [`AppBillingSettings`]. Sealed: it cannot be implemented outside this crate.
pub trait BillingSettingsBody: sealed::Sealed + Serialize {}
impl BillingSettingsBody for AppBillingSettings {}
impl BillingSettingsBody for AppBillingSettingsUpdate {}

/// The recommended body for `update_app_billing_settings`: every key the server's PUT accepts,
/// each optional. An unset field (`None`) is never sent, so the server keeps its stored value.
///
/// ```
/// # use copepod_sdk::AppBillingSettingsUpdate;
/// let body = AppBillingSettingsUpdate {
///     statement_name: Some("Shop".into()),
///     ..Default::default()
/// };
/// assert_eq!(serde_json::to_string(&body).unwrap(), r#"{"statement_name":"Shop"}"#);
/// ```
///
/// Sending an empty or whitespace-only string for `statement_name`, `signup_return_url` or
/// `mollie_profile_id` clears that value on the server. This type has no way to send an
/// explicit `null` (clearing `trial_plan_slug`, `billing_manage_url` or `google_play`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AppBillingSettingsUpdate {
    /// Whether registration needs a billing intent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registration_requires_billing: Option<bool>,
    /// Amount authorised at trial start, in cents.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trial_authorization_amount_cents: Option<i64>,
    /// Days of grace after a trial.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trial_grace_days: Option<i32>,
    /// Countries a buyer may bill from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_billing_countries: Option<Vec<String>>,
    /// Whether a trial needs a payment method.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trial_requires_payment_method: Option<bool>,
    /// Plan slug a trial starts on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trial_plan_slug: Option<String>,
    /// Whether lifecycle emails are sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lifecycle_emails_enabled: Option<bool>,
    /// Page the lifecycle emails link to for managing billing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub billing_manage_url: Option<String>,
    /// Days before renewal a reminder is sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub renewal_reminder_days: Option<i64>,
    /// Name shown on payment descriptions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statement_name: Option<String>,
    /// Page the buyer returns to after sign-up checkout.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signup_return_url: Option<String>,
    /// Mollie profile the app sells under. A server without Mollie profile support drops this
    /// key silently, so check the returned settings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mollie_profile_id: Option<String>,
    /// Google Play package and products. A server without Google Play support
    /// drops this key silently, so check the returned settings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub google_play: Option<GooglePlayAppSettings>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscountCampaign {
    pub id: String,
    pub org_id: String,
    pub app_id: String,
    pub name: String,
    #[serde(default)]
    pub code: Option<String>,
    pub active: bool,
    pub auto_apply: bool,
    #[serde(default)]
    pub show_on_pricing: bool,
    pub discount_type: String,
    pub discount_value: i64,
    pub duration_cycles: i32,
    #[serde(default)]
    pub applies_to_plan_slugs: Vec<String>,
    #[serde(default)]
    pub starts_at: Option<String>,
    #[serde(default)]
    pub ends_at: Option<String>,
    #[serde(default)]
    pub max_redemptions: Option<i64>,
    pub per_email_limit: i32,
    pub created: String,
    pub updated: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscountCampaignInput {
    pub name: String,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub auto_apply: bool,
    #[serde(default)]
    pub show_on_pricing: bool,
    pub discount_type: String,
    pub discount_value: i64,
    pub duration_cycles: i32,
    #[serde(default)]
    pub applies_to_plan_slugs: Vec<String>,
    #[serde(default)]
    pub starts_at: Option<String>,
    #[serde(default)]
    pub ends_at: Option<String>,
    #[serde(default)]
    pub max_redemptions: Option<i64>,
    #[serde(default)]
    pub per_email_limit: i32,
}

/// Query for previewing an app-user subscription plan change.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPlanChangePreviewQuery {
    pub target_plan: String,
}

/// Request body for applying an app-user subscription plan change.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPlanChangeRequest {
    pub target_plan: String,
    #[serde(default)]
    pub accepted_terms_version: Option<String>,
    #[serde(default)]
    pub accepted_immediate_service: bool,
    #[serde(default)]
    pub accepted_price: bool,
    #[serde(default)]
    pub redirect_url: Option<String>,
}

/// Pending app-user plan change returned with plan-change previews.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingAppPlanChange {
    pub target_plan: String,
    pub direction: String,
    pub status: String,
    pub effective_at: String,
}

/// Server-calculated preview for app-user subscription plan changes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPlanChangePreview {
    pub current_plan: String,
    pub target_plan: String,
    pub direction: String,
    pub current_period_start: String,
    pub current_period_end: String,
    pub old_recurring_cents: i64,
    pub new_recurring_cents: i64,
    pub prorated_charge_cents: i64,
    pub currency: String,
    pub effective_at: String,
    pub checkout_required: bool,
    #[serde(default)]
    pub pending_change: Option<PendingAppPlanChange>,
}

/// Result of submitting or cancelling an app-user plan change.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPlanChangeResponse {
    pub status: String,
    pub preview: AppPlanChangePreview,
    #[serde(default)]
    pub checkout_url: Option<String>,
    #[serde(default)]
    pub payment_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiUsageStatus {
    pub period_start: String,
    pub period_end: String,
    pub currency: String,
    pub budget_cents: i64,
    pub used_cents: i64,
    pub remaining_cents: i64,
    pub remaining_ratio: f64,
    pub allowed_models: Vec<String>,
    #[serde(default)]
    pub default_model: Option<String>,
    #[serde(default)]
    pub suggested_model: Option<String>,
    /// Credits left across the monthly allowance and top-ups (equals
    /// `remaining_cents`). Absent on servers without the credit ledger.
    #[serde(default)]
    pub credit_remaining_total: Option<i64>,
    /// Unexpired top-up grants. Absent on servers without the credit ledger.
    #[serde(default)]
    pub credit_topups: Option<Vec<crate::models::CreditTopup>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiUsageCheckRequest {
    pub model: String,
    #[serde(default)]
    pub estimated_input_tokens: Option<i64>,
    #[serde(default)]
    pub estimated_output_tokens: Option<i64>,
    #[serde(default)]
    pub usage_unit: Option<String>,
    #[serde(default)]
    pub estimated_input_units: Option<i64>,
    #[serde(default)]
    pub estimated_output_units: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiUsageCheckResponse {
    pub allowed: bool,
    #[serde(default)]
    pub reason: Option<String>,
    pub status: AiUsageStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiUsageReportRequest {
    pub model: String,
    pub operation: String,
    pub input_tokens: i64,
    pub output_tokens: i64,
    #[serde(default)]
    pub usage_unit: Option<String>,
    #[serde(default)]
    pub input_units: Option<i64>,
    #[serde(default)]
    pub output_units: Option<i64>,
    #[serde(default)]
    pub estimated: bool,
    /// Stable identifier used to deduplicate retries of this usage report.
    pub request_id: String,
    /// Ledger kind: `ai` (the default when absent) or `ai:<name>`.
    /// `connector:*` kinds are refused here; use the credits report instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiUsageReportResponse {
    pub event_id: String,
    pub cost_micro_eur: i64,
    pub status: AiUsageStatus,
}

#[cfg(test)]
mod tests {
    use super::{AiUsageCheckRequest, AiUsageReportRequest};

    #[test]
    fn audio_usage_check_serializes_optional_units() {
        let value = serde_json::to_value(AiUsageCheckRequest {
            model: "voxtral-mini-latest".to_string(),
            estimated_input_tokens: None,
            estimated_output_tokens: None,
            usage_unit: Some("audio_seconds".to_string()),
            estimated_input_units: Some(45),
            estimated_output_units: Some(0),
        })
        .unwrap();

        assert_eq!(value["usage_unit"], "audio_seconds");
        assert_eq!(value["estimated_input_units"], 45);
        assert_eq!(value["estimated_output_units"], 0);
    }

    #[test]
    fn audio_usage_report_serializes_optional_units() {
        let value = serde_json::to_value(AiUsageReportRequest {
            model: "voxtral-mini-latest".to_string(),
            operation: "transcribe_audio".to_string(),
            input_tokens: 0,
            output_tokens: 0,
            usage_unit: Some("audio_seconds".to_string()),
            input_units: Some(45),
            output_units: Some(0),
            estimated: true,
            request_id: "usage-request-1".to_string(),
            kind: None,
        })
        .unwrap();

        assert_eq!(value["usage_unit"], "audio_seconds");
        assert_eq!(value["input_units"], 45);
        assert_eq!(value["output_units"], 0);
        assert_eq!(value["request_id"], "usage-request-1");
        assert!(value.get("kind").is_none(), "an unset kind is not sent");
    }

    #[test]
    fn ai_usage_status_decodes_with_and_without_credit_fields() {
        let old = r#"{"period_start":"a","period_end":"b","currency":"EUR","budget_cents":250,
            "used_cents":10,"remaining_cents":240,"remaining_ratio":0.96,
            "allowed_models":[],"default_model":null,"suggested_model":null}"#;
        let status: super::AiUsageStatus = serde_json::from_str(old).unwrap();
        assert_eq!(status.credit_remaining_total, None);
        assert!(status.credit_topups.is_none());

        let new = old.replace(
            "\"suggested_model\":null}",
            r#""suggested_model":null,"credit_remaining_total":240,
               "credit_topups":[{"grant_id":"g1","remaining":40,"expires_at":"2027-01-01T00:00:00Z"}]}"#,
        );
        let status: super::AiUsageStatus = serde_json::from_str(&new).unwrap();
        assert_eq!(status.credit_remaining_total, Some(240));
        let topups = status.credit_topups.unwrap();
        assert_eq!(topups[0].grant_id, "g1");
        assert_eq!(topups[0].remaining, 40);
    }

    #[test]
    fn usage_report_serializes_an_ai_kind() {
        let request: AiUsageReportRequest = serde_json::from_value(serde_json::json!({
            "model": "m", "operation": "chat", "input_tokens": 1, "output_tokens": 1,
            "request_id": "r", "kind": "ai:chat"
        }))
        .unwrap();
        assert_eq!(serde_json::to_value(&request).unwrap()["kind"], "ai:chat");
    }

    #[test]
    fn usage_report_rejects_a_missing_idempotency_key() {
        let value = serde_json::json!({
            "model": "mistral-small-latest",
            "operation": "chat",
            "input_tokens": 10,
            "output_tokens": 5
        });

        assert!(serde_json::from_value::<AiUsageReportRequest>(value).is_err());
    }
}
