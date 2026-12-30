use reqwest::Method;

use crate::api::path::route;

use crate::error::Result;
use crate::{
    CopepodClient, CopepodError, MeBillingSummary, MeCheckoutRequest, MeCheckoutResponse,
    MeGooglePlayPurchaseRequest, MeGooglePlayPurchaseResponse, MeGooglePlayStatus,
    MePaymentRecoveryRequest, MePaymentRecoveryResponse, MeReceiptList, MeTrialStartRequest,
    MeTrialStartResponse,
};

/// The server's limit on a Google Play purchase token, in characters.
const MAX_PURCHASE_TOKEN_CHARS: usize = 1500;

pub(crate) fn validate_idempotency_key(key: &str) -> Result<()> {
    if key.is_empty()
        || key.len() > 160
        || !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
    {
        return Err(CopepodError::InvalidArgument(
            "Idempotency key must be 1–160 ASCII letters, digits, '.', ':', '_' or '-'".into(),
        ));
    }
    Ok(())
}

impl CopepodClient {
    /// Start the signed-in app user's no-card trial.
    ///
    /// `POST api/platform/orgs/{org}/apps/{app}/auth/{collection}/me/subscription/trial`
    /// with the app-user bearer token. Errors: `billing_country_not_supported`
    /// (422), `subscription_exists` (409), `trial_already_used` (409),
    /// `trial_unavailable` (422; also returned when the app is in card-trial
    /// mode and offers no no-card trial). Older servers return 404.
    pub async fn me_start_trial(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        body: &MeTrialStartRequest,
    ) -> Result<MeTrialStartResponse> {
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/subscription/trial",
                org_id,
                app_id,
                collection
            ),
            body,
        )
        .await
    }

    /// Start a paid checkout for the signed-in app user.
    ///
    /// `POST .../auth/{collection}/me/subscription/checkout` with the app-user
    /// bearer token and an `Idempotency-Key` (1-160 ASCII letters, digits,
    /// `.:_-`); reuse the key and unchanged body to recover a lost response. A 503
    /// `billing_reconciliation_required` ([`CopepodError::is_billing_reconciliation_required`];
    /// older servers send the 503 without a code) means the outcome at the payment provider is
    /// unknown: check it, then send the same request again.
    /// A present `redirect_url` must be non-empty; current servers require it
    /// (missing or empty is a 400 with no error code), and it must be an absolute HTTPS URL (400
    /// otherwise; plain `http` only for localhost). Errors: 422 `redirect_url_not_allowed` (HTTPS,
    /// but not one of the app's redirect origins); 422
    /// `billing_interval_unavailable`, `billing_country_not_supported`,
    /// `discount_code_invalid`, `discount_code_exhausted`; 409
    /// `subscription_active` (a paid subscription is already active or in
    /// grace, or the user has a live Mollie subscription, including a card
    /// trial); 409 when the `Idempotency-Key` was already used with a
    /// different body; 409 `checkout_pending` while an earlier checkout is open
    /// and its Mollie payment has not expired (a replay with the same key and
    /// body still returns the original response). The `checkout_pending` body
    /// carries `checkout_url` (nullable) and `expires_at` at its top level;
    /// read them with [`CopepodError::checkout_pending_details`].
    /// Invalid arguments fail offline. Older
    /// servers return 404. While the user has a live Google Play purchase,
    /// this, the trial start and payment recovery answer 409
    /// `managed_by_google_play`
    /// ([`CopepodError::is_managed_by_google_play`]).
    pub async fn me_start_checkout(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        idempotency_key: &str,
        body: &MeCheckoutRequest,
    ) -> Result<MeCheckoutResponse> {
        validate_idempotency_key(idempotency_key)?;
        if body
            .redirect_url
            .as_deref()
            .is_some_and(|u| u.trim().is_empty())
        {
            return Err(CopepodError::InvalidArgument(
                "redirect_url must not be empty".into(),
            ));
        }
        let response = self
            .auth_request(
                Method::POST,
                &route!("api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/subscription/checkout", org_id, app_id, collection),
            )
            .await?
            .header("Idempotency-Key", idempotency_key)
            .json(body)
            .send()
            .await?;
        CopepodClient::handle_response_pub(response).await
    }

    /// Billing summary of the signed-in app user, covering every subscription
    /// state (`none`, `trialing`, `active`, `past_due`, `cancelled`, `expired`).
    ///
    /// `GET .../auth/{collection}/me/billing` with the app-user bearer token.
    /// `next_charge` is null unless a Mollie subscription exists. Another
    /// app's token is a 401. Older servers return 404.
    pub async fn me_billing_summary(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
    ) -> Result<MeBillingSummary> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/billing",
            org_id,
            app_id,
            collection
        ))
        .await
    }

    /// The signed-in app user's receipts, newest first.
    ///
    /// `GET .../me/billing/receipts` with the app-user bearer token. `limit`
    /// must be 1-100 and `offset` 0 or more (the server answers 400
    /// otherwise); both are validated offline and sent only when `Some`. The
    /// server defaults are limit 50, offset 0. Older servers return 404.
    pub async fn me_list_receipts(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> Result<MeReceiptList> {
        if limit.is_some_and(|l| !(1..=100).contains(&l)) {
            return Err(CopepodError::InvalidArgument(
                "limit must be between 1 and 100".into(),
            ));
        }
        if offset.is_some_and(|o| o < 0) {
            return Err(CopepodError::InvalidArgument(
                "offset must be 0 or more".into(),
            ));
        }
        let mut params = Vec::new();
        if let Some(l) = limit {
            params.push(format!("limit={l}"));
        }
        if let Some(o) = offset {
            params.push(format!("offset={o}"));
        }
        let query = if params.is_empty() {
            String::new()
        } else {
            format!("?{}", params.join("&"))
        };
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/billing/receipts{query}",
            org_id,
            app_id,
            collection
        ))
        .await
    }

    /// One of the caller's receipts as a standalone HTML page.
    ///
    /// `GET .../me/billing/receipts/{receipt_id}` with the app-user bearer
    /// token. `receipt_id` must be non-empty and use only `[A-Za-z0-9_-]`. Errors: 404
    /// `receipt_not_found` (also for another user's or app's receipt). Older
    /// servers return 404 without that code.
    pub async fn me_get_receipt_html(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        receipt_id: &str,
    ) -> Result<String> {
        if receipt_id.is_empty()
            || !receipt_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return Err(CopepodError::InvalidArgument(
                "receipt_id must be non-empty and use only ASCII letters, digits, '-' or '_'"
                    .into(),
            ));
        }
        let resp = self
            .auth_request(
                Method::GET,
                &route!("api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/billing/receipts/{receipt_id}", org_id, app_id, collection, receipt_id),
            )
            .await?
            .send()
            .await?;
        if resp.status().is_success() {
            return Ok(resp.text().await?);
        }
        CopepodClient::handle_response_pub::<String>(resp).await
    }

    /// Start a checkout for the outstanding amount of a past-due subscription.
    ///
    /// `POST .../me/billing/payment-recovery` with the app-user bearer token
    /// and an `Idempotency-Key` (1-160 ASCII letters, digits, `.:_-`). While
    /// the episode's earlier recovery payment is open the same checkout is
    /// returned. `redirect_url` must be non-empty (and an absolute HTTPS URL
    /// server-side; unlike other routes, a URL that is not HTTPS is also 422
    /// `redirect_url_not_allowed`, not a 400). A 503 `billing_reconciliation_required`
    /// ([`CopepodError::is_billing_reconciliation_required`]; older servers send the 503 without
    /// a code) means the outcome at the payment provider is unknown: check it, then send the same
    /// request again. Errors: 409 `not_past_due`, `recovery_unavailable`,
    /// `recovery_processing` (a recovery payment is being processed; poll
    /// [`CopepodClient::me_billing_summary`]); 422 `redirect_url_not_allowed`.
    /// While past due, `me_start_checkout` answers 409 `subscription_past_due`.
    /// Older servers return 404.
    pub async fn me_start_payment_recovery(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        idempotency_key: &str,
        body: &MePaymentRecoveryRequest,
    ) -> Result<MePaymentRecoveryResponse> {
        validate_idempotency_key(idempotency_key)?;
        if body.redirect_url.trim().is_empty() {
            return Err(CopepodError::InvalidArgument(
                "redirect_url must not be empty".into(),
            ));
        }
        let response = self
            .auth_request(
                Method::POST,
                &route!("api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/billing/payment-recovery", org_id, app_id, collection),
            )
            .await?
            .header("Idempotency-Key", idempotency_key)
            .json(body)
            .send()
            .await?;
        CopepodClient::handle_response_pub(response).await
    }

    /// What the signed-in app user can buy on Google Play.
    ///
    /// `GET .../auth/{collection}/me/billing/google-play` with the app-user
    /// bearer token. The first call creates the `account_id`.
    /// `replaces_purchase_token` in the answer is a secret: never log it. Older
    /// servers return 404.
    pub async fn me_google_play_status(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
    ) -> Result<MeGooglePlayStatus> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/billing/google-play",
            org_id,
            app_id,
            collection
        ))
        .await
    }

    /// Link a Google Play purchase to the signed-in app user.
    ///
    /// `POST .../auth/{collection}/me/billing/google-play/purchases` with the
    /// app-user bearer token. Idempotent by token. The token must be 1 to 1,500
    /// characters ([`CopepodError::InvalidArgument`] otherwise, before any
    /// request). The server allows 10 calls per user and minute (429). Errors:
    /// 409 `purchase_belongs_to_another_account`,
    /// `subscription_active_elsewhere` (Google refunds the purchase),
    /// `charged_twice` (one of the two plans needs a refund); 422
    /// `purchase_not_valid`, `google_play_not_configured`; 503
    /// `google_play_unavailable`, `store_purchases_upgrading` (retry both).
    /// Older servers return 404.
    pub async fn me_google_play_link_purchase(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        body: &MeGooglePlayPurchaseRequest,
    ) -> Result<MeGooglePlayPurchaseResponse> {
        let chars = body.purchase_token.chars().count();
        if !(1..=MAX_PURCHASE_TOKEN_CHARS).contains(&chars) {
            return Err(CopepodError::InvalidArgument(
                "purchase_token must be 1 to 1500 characters".into(),
            ));
        }
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/billing/google-play/purchases",
                org_id,
                app_id,
                collection
            ),
            body,
        )
        .await
    }
}
