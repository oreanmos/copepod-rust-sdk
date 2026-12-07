use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{
    EventSubscription, EventSubscriptionCreate, ItemsResponse, OutboundWebhook,
    OutboundWebhookCreate, OutboundWebhookCreated, OutboundWebhookTestResponse,
    OutboundWebhookUpdate, WebhookDelivery,
};

impl CopepodClient {
    /// List outbound webhooks for an app.
    pub async fn list_webhooks(&self, app_id: &str) -> Result<ItemsResponse<OutboundWebhook>> {
        self.get(&route!("api/platform/apps/{app_id}/webhooks", app_id))
            .await
    }

    /// Create an outbound webhook.
    pub async fn create_webhook(
        &self,
        app_id: &str,
        body: &OutboundWebhookCreate,
    ) -> Result<OutboundWebhookCreated> {
        self.post(&route!("api/platform/apps/{app_id}/webhooks", app_id), body)
            .await
    }

    /// Update an outbound webhook.
    pub async fn update_webhook(
        &self,
        app_id: &str,
        webhook_id: &str,
        body: &OutboundWebhookUpdate,
    ) -> Result<OutboundWebhook> {
        self.patch(
            &route!(
                "api/platform/apps/{app_id}/webhooks/{webhook_id}",
                app_id,
                webhook_id
            ),
            body,
        )
        .await
    }

    /// Delete an outbound webhook.
    pub async fn delete_webhook(&self, app_id: &str, webhook_id: &str) -> Result<()> {
        self.delete(&route!(
            "api/platform/apps/{app_id}/webhooks/{webhook_id}",
            app_id,
            webhook_id
        ))
        .await
    }

    /// Test a webhook by sending a test payload.
    pub async fn test_webhook(
        &self,
        app_id: &str,
        webhook_id: &str,
    ) -> Result<OutboundWebhookTestResponse> {
        self.post(
            &route!(
                "api/platform/apps/{app_id}/webhooks/{webhook_id}/test",
                app_id,
                webhook_id
            ),
            &serde_json::json!({}),
        )
        .await
    }

    /// List recent deliveries for a webhook.
    pub async fn list_deliveries(
        &self,
        app_id: &str,
        webhook_id: &str,
    ) -> Result<ItemsResponse<WebhookDelivery>> {
        self.get(&route!(
            "api/platform/apps/{app_id}/webhooks/{webhook_id}/deliveries",
            app_id,
            webhook_id
        ))
        .await
    }

    /// List event subscriptions for an app.
    pub async fn list_event_subscriptions(
        &self,
        app_id: &str,
    ) -> Result<ItemsResponse<EventSubscription>> {
        self.get(&route!(
            "api/platform/apps/{app_id}/events/subscriptions",
            app_id
        ))
        .await
    }

    /// Create an event subscription.
    pub async fn create_event_subscription(
        &self,
        app_id: &str,
        body: &EventSubscriptionCreate,
    ) -> Result<EventSubscription> {
        self.post(
            &route!("api/platform/apps/{app_id}/events/subscriptions", app_id),
            body,
        )
        .await
    }

    /// Delete an event subscription.
    pub async fn delete_event_subscription(&self, app_id: &str, sub_id: &str) -> Result<()> {
        self.delete(&route!(
            "api/platform/apps/{app_id}/events/subscriptions/{sub_id}",
            app_id,
            sub_id
        ))
        .await
    }
}
