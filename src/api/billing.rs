use reqwest::Method;
use serde_json::Value;

use crate::api::billing_self_service::validate_idempotency_key;
use crate::api::path::{route, with_query};
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{
    AiUsageCheckRequest, AiUsageCheckResponse, AiUsageReportRequest, AiUsageReportResponse,
    AiUsageStatus, AppBillingCatalog, AppBillingSettings, AppPlanChangePreview,
    AppPlanChangeRequest, AppPlanChangeResponse, BillingIntentCheckoutRequest,
    BillingIntentCheckoutResponse, BillingIntentCreate, BillingIntentResponse, BillingSettingsBody,
    CheckoutSession, DiscountCampaign, DiscountCampaignInput, Plan,
    RegisterWithBillingIntentRequest, Subscription,
};

impl CopepodClient {
    /// Get billing/subscription status for an organization.
    pub async fn get_billing_status(&self, org_id: &str) -> Result<Subscription> {
        self.get(&route!("api/platform/orgs/{org_id}/billing", org_id))
            .await
    }

    /// Create a checkout session for an organization; the body is a [`crate::OrgCheckoutRequest`].
    ///
    /// `idempotency_key` is 1-160 ASCII letters, digits or `.:_-`. Keep it with the order: after a lost
    /// response or a 503 `billing_reconciliation_required`, send the same key and body again, because
    /// a new key can charge twice.
    pub async fn create_checkout_idempotent(
        &self,
        org_id: &str,
        idempotency_key: &str,
        body: &impl serde::Serialize,
    ) -> Result<CheckoutSession> {
        validate_idempotency_key(idempotency_key)?;
        let response = self
            .auth_request(
                Method::POST,
                &route!("api/platform/orgs/{org_id}/billing/checkout", org_id),
            )
            .await?
            .header("Idempotency-Key", idempotency_key)
            .json(body)
            .send()
            .await?;
        CopepodClient::handle_response_pub(response).await
    }

    /// Create a checkout session without an `Idempotency-Key`, which the server refuses with 400.
    #[deprecated(note = "the server needs an `Idempotency-Key`; use `create_checkout_idempotent`")]
    pub async fn create_checkout(
        &self,
        org_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<CheckoutSession> {
        self.post(
            &route!("api/platform/orgs/{org_id}/billing/checkout", org_id),
            body,
        )
        .await
    }

    /// List available plans for an organization: the platform's plans, which are
    /// the same for every one. The server has no plan list below an
    /// organization, so `org_id` is checked but not sent.
    pub async fn list_plans(&self, org_id: &str) -> Result<Vec<Plan>> {
        crate::api::path::validate_segment("org_id", org_id)?;
        self.get("api/platform/plans").await
    }

    /// Update the plan for a subscription.
    pub async fn update_plan(&self, org_id: &str, body: &impl serde::Serialize) -> Result<Value> {
        self.put(
            &route!("api/platform/orgs/{org_id}/billing/plan", org_id),
            body,
        )
        .await
    }

    /// Cancel the subscription for an organization.
    pub async fn cancel_subscription(&self, org_id: &str) -> Result<()> {
        self.post_empty(
            &route!("api/platform/orgs/{org_id}/billing/cancel", org_id),
            &serde_json::json!({}),
        )
        .await
    }

    /// List payment history for an organization.
    pub async fn list_payments(&self, org_id: &str) -> Result<Value> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/billing/payments",
            org_id
        ))
        .await
    }

    /// Get usage metrics for an organization.
    pub async fn get_usage(&self, org_id: &str) -> Result<Value> {
        self.get(&route!("api/platform/orgs/{org_id}/usage", org_id))
            .await
    }

    /// Update entitlements for an organization (billing context).
    pub async fn update_billing_entitlements(
        &self,
        org_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<Value> {
        self.put(
            &route!("api/platform/orgs/{org_id}/billing/entitlements", org_id),
            body,
        )
        .await
    }

    /// Fetch the public app billing catalog.
    pub async fn get_app_billing_catalog(
        &self,
        org_id: &str,
        app_id: &str,
    ) -> Result<AppBillingCatalog> {
        self.get_public(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/billing/catalog",
            org_id,
            app_id
        ))
        .await
    }

    /// Fetch app billing signup/trial settings.
    pub async fn get_app_billing_settings(
        &self,
        org_id: &str,
        app_id: &str,
    ) -> Result<AppBillingSettings> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/billing/settings",
            org_id,
            app_id
        ))
        .await
    }

    /// Update app billing signup/trial settings.
    ///
    /// Send an [`AppBillingSettingsUpdate`](crate::AppBillingSettingsUpdate) to change only the
    /// fields you set: unset fields are not sent and the server keeps them. An
    /// [`AppBillingSettings`] body also works, but it
    /// re-sends every older field as read (`trial_plan_slug: None` clears it).
    pub async fn update_app_billing_settings(
        &self,
        org_id: &str,
        app_id: &str,
        body: &impl BillingSettingsBody,
    ) -> Result<AppBillingSettings> {
        self.put(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/billing/settings",
                org_id,
                app_id
            ),
            body,
        )
        .await
    }

    /// List app discount campaigns.
    pub async fn list_app_discount_campaigns(
        &self,
        org_id: &str,
        app_id: &str,
    ) -> Result<Vec<DiscountCampaign>> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/billing/discounts",
            org_id,
            app_id
        ))
        .await
    }

    /// Create an app discount campaign.
    pub async fn create_app_discount_campaign(
        &self,
        org_id: &str,
        app_id: &str,
        body: &DiscountCampaignInput,
    ) -> Result<DiscountCampaign> {
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/billing/discounts",
                org_id,
                app_id
            ),
            body,
        )
        .await
    }

    /// Update an app discount campaign.
    pub async fn update_app_discount_campaign(
        &self,
        org_id: &str,
        app_id: &str,
        campaign_id: &str,
        body: &DiscountCampaignInput,
    ) -> Result<DiscountCampaign> {
        self.put(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/billing/discounts/{campaign_id}",
                org_id,
                app_id,
                campaign_id
            ),
            body,
        )
        .await
    }

    /// Delete an app discount campaign.
    pub async fn delete_app_discount_campaign(
        &self,
        org_id: &str,
        app_id: &str,
        campaign_id: &str,
    ) -> Result<Value> {
        let resp = self
            .auth_request(
                Method::DELETE,
                &route!(
                    "api/platform/orgs/{org_id}/apps/{app_id}/billing/discounts/{campaign_id}",
                    org_id,
                    app_id,
                    campaign_id
                ),
            )
            .await?
            .send()
            .await?;
        CopepodClient::handle_response_pub(resp).await
    }

    /// Create a public pre-registration billing intent.
    pub async fn create_app_billing_intent(
        &self,
        org_id: &str,
        app_id: &str,
        body: &BillingIntentCreate,
    ) -> Result<BillingIntentResponse> {
        self.post_public(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/billing/intents",
                org_id,
                app_id
            ),
            body,
        )
        .await
    }

    /// Create or recover an intent using a caller-persisted operation key.
    /// Reuse the key and unchanged body after response loss. A different body
    /// with the same key returns an API conflict; this method never retries it.
    pub async fn create_app_billing_intent_idempotent(
        &self,
        org_id: &str,
        app_id: &str,
        idempotency_key: &str,
        body: &BillingIntentCreate,
    ) -> Result<BillingIntentResponse> {
        if idempotency_key.is_empty()
            || idempotency_key.len() > 160
            || !idempotency_key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
        {
            return Err(crate::CopepodError::InvalidArgument(
                "Idempotency key must be 1–160 ASCII letters, digits, '.', ':', '_' or '-'".into(),
            ));
        }
        let response = self
            .request(
                Method::POST,
                &route!(
                    "api/platform/orgs/{org_id}/apps/{app_id}/billing/intents/recoverable",
                    org_id,
                    app_id
                ),
            )
            .header("Idempotency-Key", idempotency_key)
            .json(body)
            .send()
            .await?;
        CopepodClient::handle_response_pub(response).await
    }

    /// Fetch a public pre-registration billing intent.
    pub async fn get_app_billing_intent(
        &self,
        org_id: &str,
        app_id: &str,
        intent_id: &str,
    ) -> Result<BillingIntentResponse> {
        self.get_public(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/billing/intents/{intent_id}",
            org_id,
            app_id,
            intent_id
        ))
        .await
    }

    /// Start Mollie checkout for a pre-registration billing intent.
    pub async fn checkout_app_billing_intent(
        &self,
        org_id: &str,
        app_id: &str,
        intent_id: &str,
        body: &BillingIntentCheckoutRequest,
    ) -> Result<BillingIntentCheckoutResponse> {
        self.post_public(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/billing/intents/{intent_id}/checkout",
                org_id,
                app_id,
                intent_id
            ),
            body,
        )
        .await
    }

    /// Register an app user by consuming a paid billing intent.
    pub async fn register_with_billing_intent(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        body: &RegisterWithBillingIntentRequest,
    ) -> Result<crate::models::AuthResponse> {
        if let Some(consent) = &body.marketing_consent {
            consent.validate()?;
        }
        self.post_public(
            &route!("api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/register-with-billing-intent", org_id, app_id, collection),
            body,
        )
        .await
    }

    /// Preview an app-user plan change using the caller's app-user bearer token.
    pub async fn preview_app_user_plan_change(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        target_plan: &str,
    ) -> Result<AppPlanChangePreview> {
        self.get(&with_query(
            route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/subscription/change-preview",
                org_id,
                app_id,
                collection
            ),
            &[("target_plan", target_plan)],
        ))
        .await
    }

    /// Submit an app-user plan change using the caller's app-user bearer token.
    ///
    /// `idempotency_key` is 1-160 ASCII letters, digits or `.:_-`. Keep it with the order: after a lost
    /// response or a 503 `billing_reconciliation_required`, send the same key and body again, because
    /// a new key can charge twice.
    ///
    /// A 503 `billing_reconciliation_required` ([`crate::CopepodError::is_billing_reconciliation_required`];
    /// older servers send the 503 without a code) means the outcome at the payment provider is
    /// unknown. A `redirect_url` is checked as on checkout (400 with no code if not HTTPS, 422
    /// `redirect_url_not_allowed` if the origin is not allowed).
    pub async fn change_app_user_plan_idempotent(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        idempotency_key: &str,
        body: &AppPlanChangeRequest,
    ) -> Result<AppPlanChangeResponse> {
        validate_idempotency_key(idempotency_key)?;
        let response = self
            .auth_request(
                Method::POST,
                &route!("api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/subscription/change", org_id, app_id, collection),
            )
            .await?
            .header("Idempotency-Key", idempotency_key)
            .json(body)
            .send()
            .await?;
        CopepodClient::handle_response_pub(response).await
    }

    /// Submit an app-user plan change without an `Idempotency-Key`, which the server refuses with 400.
    #[deprecated(
        note = "the server needs an `Idempotency-Key`; use `change_app_user_plan_idempotent`"
    )]
    pub async fn change_app_user_plan(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        body: &AppPlanChangeRequest,
    ) -> Result<AppPlanChangeResponse> {
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/subscription/change",
                org_id,
                app_id,
                collection
            ),
            body,
        )
        .await
    }

    /// Cancel the current app-user's scheduled downgrade.
    pub async fn cancel_app_user_plan_change(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
    ) -> Result<AppPlanChangeResponse> {
        let resp = self
            .auth_request(
                Method::DELETE,
                &route!("api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/subscription/change", org_id, app_id, collection),
            )
            .await?
            .send()
            .await?;
        CopepodClient::handle_response_pub(resp).await
    }

    /// Cancel the current app user's active subscription.
    pub async fn cancel_current_app_subscription(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
    ) -> Result<Value> {
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/subscription/cancel",
                org_id,
                app_id,
                collection
            ),
            &serde_json::json!({}),
        )
        .await
    }

    /// Fetch the current app user's hosted AI usage status.
    pub async fn get_current_ai_usage(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
    ) -> Result<AiUsageStatus> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/ai-usage",
            org_id,
            app_id,
            collection
        ))
        .await
    }

    /// Check whether a hosted AI request is allowed for the current app user.
    pub async fn check_current_ai_usage(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        body: &AiUsageCheckRequest,
    ) -> Result<AiUsageCheckResponse> {
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/ai-usage/check",
                org_id,
                app_id,
                collection
            ),
            body,
        )
        .await
    }

    /// Report hosted AI token usage for the current app user.
    pub async fn report_current_ai_usage(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        body: &AiUsageReportRequest,
    ) -> Result<AiUsageReportResponse> {
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me/ai-usage/report",
                org_id,
                app_id,
                collection
            ),
            body,
        )
        .await
    }
}
