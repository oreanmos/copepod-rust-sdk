use serde::{Deserialize, Serialize};

/// Optional country evidence sent with a billing country.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BillingEvidence {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_country: Option<String>,
}

/// Public signup policy needed to decide whether billing can start in an app.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppBillingSignupPolicy {
    pub registration_requires_billing: bool,
    #[serde(default)]
    pub allowed_billing_countries: Vec<String>,
    pub trial_requires_payment_method: bool,
    #[serde(default)]
    pub trial_plan_slug: Option<String>,
    #[serde(default)]
    pub trial_duration_days: Option<i32>,
}

/// A started no-card trial.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrialStartSummary {
    pub plan_slug: String,
    pub trial_ends_at: String,
}

/// Body for starting the signed-in user's no-card trial.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MeTrialStartRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billing_country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<BillingEvidence>,
}

/// Response of the trial start call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeTrialStartResponse {
    pub trial: TrialStartSummary,
}

/// Body for starting the signed-in user's paid checkout.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MeCheckoutRequest {
    pub plan_slug: String,
    /// `month` or `year`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billing_interval: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billing_country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<BillingEvidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promo_code: Option<String>,
    /// HTTPS return URL; the server applies its default when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redirect_url: Option<String>,
}

/// Details of a `409 checkout_pending` error from `me_start_checkout`: the
/// earlier open checkout to send the user back to. Read it with
/// `CopepodError::checkout_pending_details`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckoutPending {
    /// The open payment's checkout URL, when the server still has one.
    #[serde(default)]
    pub checkout_url: Option<String>,
    /// RFC 3339 expiry: the payment's Mollie `expiresAt`, or the session's
    /// creation time plus 6 hours.
    pub expires_at: String,
}

/// Payment redirect and billing-period anchor for app-user checkout.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeCheckoutResponse {
    pub payment_id: String,
    pub checkout_url: String,
    pub period_starts_at: String,
}

/// Typed body for app registration with country and evidence.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppRegisterRequest {
    pub email: String,
    pub password: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billing_country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<BillingEvidence>,
    /// Marketing opt-in recorded with the account; omitted from the JSON when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marketing_consent: Option<crate::models::MarketingConsent>,
    /// First-touch attribution recorded with the account; omitted from the JSON when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acquisition: Option<crate::models::LeadAcquisition>,
    /// The language of the user's auth mails, stored normalised on the record;
    /// omitted from the JSON when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

/// Successful app-user registration: tokens, the created record and the
/// no-card trial the server started, if any.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppRegisterResponse {
    pub token: String,
    pub refresh_token: String,
    /// The created user record, as the server returns it.
    pub record: serde_json::Value,
    /// Present when registration started a no-card trial.
    #[serde(default)]
    pub trial: Option<TrialStartSummary>,
}

/// Card or other payment method on the billing page and receipts. `method` is
/// Mollie's value (for example `creditcard`) or `None` when unknown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MePaymentMethod {
    pub method: Option<String>,
    pub brand: Option<String>,
    pub last4: Option<String>,
}

/// The next scheduled charge. Present only while a Mollie subscription exists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeNextCharge {
    pub amount_cents: i64,
    pub currency: String,
    pub due_at: String,
}

/// A plan change waiting for its effective date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MePendingPlanChange {
    pub plan_slug: String,
    pub effective_at: Option<String>,
    pub kind: Option<String>,
    pub status: Option<String>,
}

/// Outstanding amount while a renewal is unpaid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MePastDue {
    pub amount_cents: i64,
    pub currency: String,
    pub grace_ends_at: String,
    pub recovery_checkout_open: bool,
}

/// `GET .../me/billing`: one object for every subscription state. `status` is
/// `none`, `trialing`, `active`, `past_due`, `cancelled` or `expired`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeBillingSummary {
    pub status: String,
    pub plan_slug: Option<String>,
    pub plan_name: Option<String>,
    pub billing_interval: Option<String>,
    pub currency: Option<String>,
    pub trial_ends_at: Option<String>,
    pub current_period_start: Option<String>,
    pub current_period_end: Option<String>,
    pub cancel_at_period_end: bool,
    pub access_ends_at: Option<String>,
    pub next_charge: Option<MeNextCharge>,
    pub payment_method: Option<MePaymentMethod>,
    pub pending_plan_change: Option<MePendingPlanChange>,
    pub past_due: Option<MePastDue>,
    /// Whether the user has any `trial_history` row in this app (any plan): the
    /// free trial is already used. Defaults to `false` against servers older
    /// than this field.
    #[serde(default)]
    pub trial_used: bool,
    /// Who bills the plan: `website`, `google_play`, or `None` without a paid
    /// plan (and against servers older than this field).
    #[serde(default)]
    pub provider: Option<String>,
    /// Google's subscription page for a Google Play plan.
    #[serde(default)]
    pub manage_url: Option<String>,
}

/// One receipt in the caller's list. Amounts use the `_cents` convention.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeReceipt {
    pub id: String,
    pub receipt_number: String,
    pub paid_at: String,
    pub kind: String,
    pub description: String,
    pub plan_slug: String,
    pub billing_interval: String,
    pub period_start: Option<String>,
    pub period_end: Option<String>,
    pub amount_cents: i64,
    pub currency: String,
    pub refunded_cents: i64,
    pub refunded_at: Option<String>,
    pub status: String,
    pub payment_method: Option<MePaymentMethod>,
}

/// A page of the caller's receipts, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeReceiptList {
    pub items: Vec<MeReceipt>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

/// Body of `POST .../me/billing/payment-recovery`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MePaymentRecoveryRequest {
    pub redirect_url: String,
}

/// Checkout for the outstanding amount of an open dunning episode.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MePaymentRecoveryResponse {
    pub payment_id: String,
    pub checkout_url: String,
    pub amount_cents: i64,
    pub currency: String,
    pub grace_ends_at: String,
}

/// Body of `POST .../me/billing/google-play/purchases`. `Debug` redacts the token.
#[derive(Clone, Serialize, Deserialize)]
pub struct MeGooglePlayPurchaseRequest {
    /// Google's purchase token, 1 to 1,500 characters. It is a secret.
    pub purchase_token: String,
}

impl std::fmt::Debug for MeGooglePlayPurchaseRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MeGooglePlayPurchaseRequest { purchase_token: redacted }")
    }
}

/// The answer to a linked purchase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeGooglePlayPurchaseResponse {
    /// `active` or `pending`. A pending purchase gives no plan yet: send the
    /// token again later.
    pub status: String,
    pub summary: MeBillingSummary,
}

/// One Google Play product and base plan the app can buy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeGooglePlayProduct {
    pub product_id: String,
    pub base_plan_id: String,
    pub plan_slug: String,
    /// `month` or `year`.
    pub billing_interval: String,
}

/// `GET .../me/billing/google-play`. `Debug` redacts `replaces_purchase_token`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeGooglePlayStatus {
    /// `false` while the server cannot take a purchase (not configured, or an
    /// upgrade in progress).
    pub available: bool,
    pub package_name: Option<String>,
    /// Pass to Google as `obfuscatedAccountId`.
    pub account_id: Option<String>,
    pub products: Vec<MeGooglePlayProduct>,
    /// The token of the caller's current purchase, for an upgrade or
    /// downgrade. It is a secret.
    pub replaces_purchase_token: Option<String>,
    /// `website`, `checkout_pending` or `None`.
    pub blocked_by: Option<String>,
    /// When the paid time of a cancelled website plan ends; a Google purchase
    /// ends it early.
    #[serde(default)]
    pub website_access_ends_at: Option<String>,
}

impl std::fmt::Debug for MeGooglePlayStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MeGooglePlayStatus")
            .field("available", &self.available)
            .field("package_name", &self.package_name)
            .field("account_id", &self.account_id)
            .field("products", &self.products)
            .field(
                "replaces_purchase_token",
                &self.replaces_purchase_token.as_ref().map(|_| "redacted"),
            )
            .field("blocked_by", &self.blocked_by)
            .field("website_access_ends_at", &self.website_access_ends_at)
            .finish()
    }
}
