use crate::client::CopepodClient;

use super::{
    ScopedAiClient, ScopedAnalyticsClient, ScopedAppAuthClient, ScopedAudienceClient,
    ScopedContentClient, ScopedEmailClient, ScopedMigrationClient, ScopedOwnerAudienceClient,
    ScopedRecordCollectionClient, ScopedTrustClient,
};

/// Application-scoped client helpers.
#[derive(Debug, Clone)]
pub struct ScopedAppClient<'a> {
    client: &'a CopepodClient,
    org_id: String,
    app_id: String,
}

impl<'a> ScopedAppClient<'a> {
    pub(crate) fn new(
        client: &'a CopepodClient,
        org_id: impl Into<String>,
        app_id: impl Into<String>,
    ) -> Self {
        Self {
            client,
            org_id: org_id.into(),
            app_id: app_id.into(),
        }
    }

    /// Return the bound organization ID.
    pub fn org_id(&self) -> &str {
        &self.org_id
    }

    /// Return the bound application ID.
    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    /// Return analytics helpers bound to this application.
    pub fn analytics(&self) -> ScopedAnalyticsClient<'a> {
        ScopedAnalyticsClient::new(self.client, &self.org_id, &self.app_id)
    }

    /// Return auth helpers bound to a specific app auth collection.
    pub fn auth(&self, collection: impl Into<String>) -> ScopedAppAuthClient<'a> {
        ScopedAppAuthClient::new(self.client, &self.org_id, &self.app_id, collection)
    }

    /// Return record helpers bound to a specific collection.
    pub fn records(&self, collection: impl Into<String>) -> ScopedRecordCollectionClient<'a> {
        ScopedRecordCollectionClient::new(self.client, &self.org_id, &self.app_id, collection)
    }

    /// Return hosted AI gateway helpers bound to an app auth collection.
    pub fn ai(&self, collection: impl Into<String>) -> ScopedAiClient<'a> {
        ScopedAiClient::new(self.client, &self.org_id, &self.app_id, collection)
    }

    /// Return trust and safety helpers bound to this application.
    pub fn trust(&self) -> ScopedTrustClient<'a> {
        ScopedTrustClient::new(self.client, &self.org_id, &self.app_id)
    }

    /// Return migration helpers bound to this application.
    pub fn migrations(&self) -> ScopedMigrationClient<'a> {
        ScopedMigrationClient::new(self.client, &self.org_id, &self.app_id)
    }

    /// Return transactional email helpers bound to this application.
    pub fn email(&self) -> ScopedEmailClient<'a> {
        ScopedEmailClient::new(self.client, &self.org_id, &self.app_id)
    }

    /// Return content-management helpers bound to this application.
    pub fn content(&self) -> ScopedContentClient<'a> {
        ScopedContentClient::new(self.client, &self.org_id, &self.app_id)
    }

    /// Return audience helpers (leads and announcements) bound to this application.
    pub fn audience(&self) -> ScopedAudienceClient<'a> {
        ScopedAudienceClient::new(self.client, &self.org_id, &self.app_id)
    }

    /// Return owner-audience (newsletter) helpers bound to this application.
    pub fn owner_audience(&self) -> ScopedOwnerAudienceClient<'a> {
        ScopedOwnerAudienceClient::new(self.client, &self.org_id, &self.app_id)
    }
}
