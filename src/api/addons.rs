//! SDK client methods for the plan-addon framework.

use crate::api::billing_self_service::validate_idempotency_key;
use crate::api::path::{encode_segment, route, with_query};
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{
    AddonCatalogEntry, FeatureDefinition, FeatureDefinitionPatch, ItemsResponse, PlanAddon,
    PlanAddonInput, SubscriptionAddon, SubscriptionAddonInput,
};
use reqwest::Method;
use serde_json::json;

impl CopepodClient {
    // ---- catalog ----

    /// List billable addons for an app, optionally annotated with whether
    /// each is bundled in the supplied plan id.
    pub async fn list_app_addons(
        &self,
        org_id: &str,
        app_id: &str,
        plan_id: Option<&str>,
    ) -> Result<ItemsResponse<AddonCatalogEntry>> {
        let mut path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/addons",
            org_id,
            app_id
        );
        if let Some(pid) = plan_id {
            path = with_query(path, &[("plan_id", pid)]);
        }
        self.get(&path).await
    }

    /// Patch a feature definition (used to flip `billable`, set price, etc.).
    pub async fn patch_feature_definition(
        &self,
        org_id: &str,
        app_id: &str,
        key: &str,
        patch: &FeatureDefinitionPatch,
    ) -> Result<FeatureDefinition> {
        self.patch(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/features/{key}",
                org_id,
                app_id; key = encode_segment("key", key)?),
            patch,
        )
        .await
    }

    // ---- plan inclusion matrix ----

    pub async fn list_plan_addons(&self, plan_id: &str) -> Result<ItemsResponse<PlanAddon>> {
        self.get(&route!("api/platform/plans/{plan_id}/addons", plan_id))
            .await
    }

    pub async fn set_plan_addons(
        &self,
        plan_id: &str,
        items: &[PlanAddonInput],
    ) -> Result<ItemsResponse<PlanAddon>> {
        self.put(
            &route!("api/platform/plans/{plan_id}/addons", plan_id),
            &json!({ "items": items }),
        )
        .await
    }

    // ---- per-org subscription cart ----

    pub async fn list_subscription_addons(
        &self,
        org_id: &str,
        app_id: &str,
    ) -> Result<ItemsResponse<SubscriptionAddon>> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/subscription/addons",
            org_id,
            app_id
        ))
        .await
    }

    /// Add an addon to the organization's subscription.
    ///
    /// `idempotency_key` is 1-160 ASCII letters, digits or `.:_-`. Keep it with the order: after a lost
    /// response or a 503 `billing_reconciliation_required`, send the same key and body again, because
    /// a new key can charge twice.
    pub async fn add_subscription_addon_idempotent(
        &self,
        org_id: &str,
        app_id: &str,
        feature_key: &str,
        idempotency_key: &str,
    ) -> Result<SubscriptionAddon> {
        validate_idempotency_key(idempotency_key)?;
        let response = self
            .auth_request(
                Method::POST,
                &route!(
                    "api/platform/orgs/{org_id}/apps/{app_id}/subscription/addons",
                    org_id,
                    app_id
                ),
            )
            .await?
            .header("Idempotency-Key", idempotency_key)
            .json(&SubscriptionAddonInput {
                feature_key: feature_key.to_string(),
            })
            .send()
            .await?;
        CopepodClient::handle_response_pub(response).await
    }

    /// Add an addon to the subscription of an organization that does not pay through Mollie. For one
    /// that does, the server refuses it with 400: use [`Self::add_subscription_addon_idempotent`].
    pub async fn add_subscription_addon(
        &self,
        org_id: &str,
        app_id: &str,
        feature_key: &str,
    ) -> Result<SubscriptionAddon> {
        self.post(
            &route!(
                "api/platform/orgs/{org_id}/apps/{app_id}/subscription/addons",
                org_id,
                app_id
            ),
            &SubscriptionAddonInput {
                feature_key: feature_key.to_string(),
            },
        )
        .await
    }

    /// Cancel an addon of the organization's subscription.
    ///
    /// `idempotency_key` is 1-160 ASCII letters, digits or `.:_-`. Keep it with the order: after a lost
    /// response or a 503 `billing_reconciliation_required`, send the same key and body again, because
    /// a new key can charge twice.
    pub async fn cancel_subscription_addon_idempotent(
        &self,
        org_id: &str,
        app_id: &str,
        feature_key: &str,
        idempotency_key: &str,
    ) -> Result<()> {
        validate_idempotency_key(idempotency_key)?;
        let response = self
            .auth_request(
                Method::DELETE,
                &route!(
                    "api/platform/orgs/{org_id}/apps/{app_id}/subscription/addons/{feature_key}",
                    org_id,
                    app_id; feature_key = encode_segment("feature_key", feature_key)?),
            )
            .await?
            .header("Idempotency-Key", idempotency_key)
            .send()
            .await?;
        CopepodClient::handle_response_pub::<serde_json::Value>(response).await?;
        Ok(())
    }

    /// Cancel an addon of an organization that does not pay through Mollie. For one that does, the
    /// server refuses it with 400: use [`Self::cancel_subscription_addon_idempotent`].
    pub async fn cancel_subscription_addon(
        &self,
        org_id: &str,
        app_id: &str,
        feature_key: &str,
    ) -> Result<()> {
        self.delete(&route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/subscription/addons/{feature_key}",
            org_id,
            app_id; feature_key = encode_segment("feature_key", feature_key)?))
            .await
    }
}
