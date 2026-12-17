use bytes::Bytes;
use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{
    ContentDeliveryEntry, ContentDeliveryOptions, ContentDeliveryQuery, ContentEntriesQuery,
    ContentEntry, ContentEntryList, ContentInvite, ContentMedia, ContentMediaDetail,
    ContentMediaList, ContentMediaQuery, ContentMediaUpdate, ContentMember, ContentMemberList,
    ContentMemberRole, ContentPreviewToken, ContentPublishRequest, ContentSettings,
    ContentSettingsUpdate, ContentSitemapItem, ContentTypeInfo, ContentTypeInput,
    ContentTypePutResult, ContentTypeSummary, ContentVersion, ContentVersionSummary,
    ContentWebhookTest, ItemsResponse, ListResult,
};

/// Content-management helpers bound to an organization and application.
#[derive(Debug, Clone)]
pub struct ScopedContentClient<'a> {
    client: &'a CopepodClient,
    org_id: String,
    app_id: String,
}

impl<'a> ScopedContentClient<'a> {
    pub(crate) fn new(client: &'a CopepodClient, org_id: &str, app_id: &str) -> Self {
        Self {
            client,
            org_id: org_id.to_string(),
            app_id: app_id.to_string(),
        }
    }

    /// List the app's content types.
    pub async fn list_types(&self) -> Result<ItemsResponse<ContentTypeSummary>> {
        self.client
            .list_content_types(&self.org_id, &self.app_id)
            .await
    }

    /// Read one content type. See [`CopepodClient::get_content_type`].
    pub async fn get_type(&self, type_name: &str) -> Result<ContentTypeInfo> {
        self.client
            .get_content_type(&self.org_id, &self.app_id, type_name)
            .await
    }

    /// Create or change a content type. See [`CopepodClient::put_content_type`].
    pub async fn put_type(
        &self,
        type_name: &str,
        input: &ContentTypeInput,
        dry_run: bool,
    ) -> Result<ContentTypePutResult> {
        self.client
            .put_content_type(&self.org_id, &self.app_id, type_name, input, dry_run)
            .await
    }

    /// Take a type back from code. See [`CopepodClient::manage_content_type_here`].
    pub async fn manage_type_here(&self, type_name: &str) -> Result<ContentTypeInfo> {
        self.client
            .manage_content_type_here(&self.org_id, &self.app_id, type_name)
            .await
    }

    /// Delete an empty type. See [`CopepodClient::delete_content_type`].
    pub async fn delete_type(&self, type_name: &str) -> Result<()> {
        self.client
            .delete_content_type(&self.org_id, &self.app_id, type_name)
            .await
    }

    /// List the entries of a type. See [`CopepodClient::list_content_entries`].
    pub async fn list_entries(
        &self,
        type_name: &str,
        query: &ContentEntriesQuery,
    ) -> Result<ContentEntryList> {
        self.client
            .list_content_entries(&self.org_id, &self.app_id, type_name, query)
            .await
    }

    /// Create a draft entry. See [`CopepodClient::create_content_entry`].
    pub async fn create_entry(
        &self,
        type_name: &str,
        data: &Value,
        idempotency_key: Option<&str>,
    ) -> Result<ContentEntry> {
        self.client
            .create_content_entry(&self.org_id, &self.app_id, type_name, data, idempotency_key)
            .await
    }

    /// Read one entry. See [`CopepodClient::get_content_entry`].
    pub async fn get_entry(&self, entry_id: &str) -> Result<ContentEntry> {
        self.client
            .get_content_entry(&self.org_id, &self.app_id, entry_id)
            .await
    }

    /// Save the whole draft of an entry. See [`CopepodClient::save_content_draft`].
    pub async fn save_draft(&self, entry_id: &str, rev: i64, data: &Value) -> Result<ContentEntry> {
        self.client
            .save_content_draft(&self.org_id, &self.app_id, entry_id, rev, data)
            .await
    }

    /// Throw the draft away. See [`CopepodClient::discard_content_draft`].
    pub async fn discard_draft(&self, entry_id: &str, rev: i64) -> Result<ContentEntry> {
        self.client
            .discard_content_draft(&self.org_id, &self.app_id, entry_id, rev)
            .await
    }

    /// Publish now or later. See [`CopepodClient::publish_content_entry`].
    pub async fn publish(
        &self,
        entry_id: &str,
        request: &ContentPublishRequest,
    ) -> Result<ContentEntry> {
        self.client
            .publish_content_entry(&self.org_id, &self.app_id, entry_id, request)
            .await
    }

    /// Cancel a waiting publish or take-down. See [`CopepodClient::cancel_content_schedule`].
    pub async fn cancel_schedule(&self, entry_id: &str, rev: i64) -> Result<ContentEntry> {
        self.client
            .cancel_content_schedule(&self.org_id, &self.app_id, entry_id, rev)
            .await
    }

    /// Take an entry off the website. See [`CopepodClient::unpublish_content_entry`].
    pub async fn unpublish(
        &self,
        entry_id: &str,
        rev: i64,
        at: Option<DateTime<Utc>>,
    ) -> Result<ContentEntry> {
        self.client
            .unpublish_content_entry(&self.org_id, &self.app_id, entry_id, rev, at)
            .await
    }

    /// Copy an entry as a new draft. See [`CopepodClient::duplicate_content_entry`].
    pub async fn duplicate(&self, entry_id: &str) -> Result<ContentEntry> {
        self.client
            .duplicate_content_entry(&self.org_id, &self.app_id, entry_id)
            .await
    }

    /// Delete an entry that is not live. See [`CopepodClient::delete_content_entry`].
    pub async fn delete_entry(&self, entry_id: &str, rev: i64) -> Result<()> {
        self.client
            .delete_content_entry(&self.org_id, &self.app_id, entry_id, rev)
            .await
    }

    /// List the published versions. See [`CopepodClient::list_content_versions`].
    pub async fn list_versions(
        &self,
        entry_id: &str,
    ) -> Result<ItemsResponse<ContentVersionSummary>> {
        self.client
            .list_content_versions(&self.org_id, &self.app_id, entry_id)
            .await
    }

    /// Read one version. See [`CopepodClient::get_content_version`].
    pub async fn get_version(&self, entry_id: &str, version: u32) -> Result<ContentVersion> {
        self.client
            .get_content_version(&self.org_id, &self.app_id, entry_id, version)
            .await
    }

    /// Copy a version into the draft. See [`CopepodClient::restore_content_version`].
    pub async fn restore_version(
        &self,
        entry_id: &str,
        version: u32,
        rev: i64,
    ) -> Result<ContentEntry> {
        self.client
            .restore_content_version(&self.org_id, &self.app_id, entry_id, version, rev)
            .await
    }

    /// Send a draft in for review. See [`CopepodClient::submit_content_entry`].
    pub async fn submit(&self, entry_id: &str, rev: i64, note: &str) -> Result<ContentEntry> {
        self.client
            .submit_content_entry(&self.org_id, &self.app_id, entry_id, rev, note)
            .await
    }

    /// Send a submitted draft back to its writer. See
    /// [`CopepodClient::send_back_content_entry`].
    pub async fn send_back(&self, entry_id: &str, rev: i64, note: &str) -> Result<ContentEntry> {
        self.client
            .send_back_content_entry(&self.org_id, &self.app_id, entry_id, rev, note)
            .await
    }

    /// List the people who write for the app and the waiting invitations. See
    /// [`CopepodClient::list_content_members`].
    pub async fn list_members(&self) -> Result<ContentMemberList> {
        self.client
            .list_content_members(&self.org_id, &self.app_id)
            .await
    }

    /// Invite a person to write or publish. See [`CopepodClient::invite_content_member`].
    pub async fn invite_member(
        &self,
        email: &str,
        role: ContentMemberRole,
    ) -> Result<ContentInvite> {
        self.client
            .invite_content_member(&self.org_id, &self.app_id, email, role)
            .await
    }

    /// Cancel an invitation. See [`CopepodClient::revoke_content_invite`].
    pub async fn revoke_invite(&self, invite_id: &str) -> Result<()> {
        self.client
            .revoke_content_invite(&self.org_id, &self.app_id, invite_id)
            .await
    }

    /// Make a person a writer or a publisher. See [`CopepodClient::set_content_member_role`].
    pub async fn set_member_role(
        &self,
        user_id: &str,
        role: ContentMemberRole,
    ) -> Result<ContentMember> {
        self.client
            .set_content_member_role(&self.org_id, &self.app_id, user_id, role)
            .await
    }

    /// Take a person's access away. See [`CopepodClient::remove_content_member`].
    pub async fn remove_member(&self, user_id: &str) -> Result<()> {
        self.client
            .remove_content_member(&self.org_id, &self.app_id, user_id)
            .await
    }

    /// List the media library. See [`CopepodClient::list_content_media`].
    pub async fn list_media(&self, query: &ContentMediaQuery) -> Result<ContentMediaList> {
        self.client
            .list_content_media(&self.org_id, &self.app_id, query)
            .await
    }

    /// Upload a picture or PDF. See [`CopepodClient::upload_content_media`].
    pub async fn upload_media(
        &self,
        bytes: Vec<u8>,
        filename: &str,
        mime: &str,
        alt: Option<&str>,
        caption: Option<&str>,
    ) -> Result<ContentMedia> {
        self.client
            .upload_content_media(
                &self.org_id,
                &self.app_id,
                bytes,
                filename,
                mime,
                alt,
                caption,
            )
            .await
    }

    /// Read one file and where it is used. See [`CopepodClient::get_content_media`].
    pub async fn get_media(&self, media_id: &str) -> Result<ContentMediaDetail> {
        self.client
            .get_content_media(&self.org_id, &self.app_id, media_id)
            .await
    }

    /// Change the description or caption. See [`CopepodClient::update_content_media`].
    pub async fn update_media(
        &self,
        media_id: &str,
        update: &ContentMediaUpdate,
    ) -> Result<ContentMedia> {
        self.client
            .update_content_media(&self.org_id, &self.app_id, media_id, update)
            .await
    }

    /// Replace the file. See [`CopepodClient::replace_content_media_file`].
    pub async fn replace_media_file(
        &self,
        media_id: &str,
        bytes: Vec<u8>,
        filename: &str,
        mime: &str,
    ) -> Result<ContentMedia> {
        self.client
            .replace_content_media_file(&self.org_id, &self.app_id, media_id, bytes, filename, mime)
            .await
    }

    /// Delete an unused file. See [`CopepodClient::delete_content_media`].
    pub async fn delete_media(&self, media_id: &str) -> Result<()> {
        self.client
            .delete_content_media(&self.org_id, &self.app_id, media_id)
            .await
    }

    /// The bytes of a file. See [`CopepodClient::view_content_media`].
    pub async fn view_media(&self, media_id: &str, width: Option<u32>) -> Result<Bytes> {
        self.client
            .view_content_media(&self.org_id, &self.app_id, media_id, width)
            .await
    }

    /// Read the website settings. See [`CopepodClient::get_content_settings`].
    pub async fn settings(&self) -> Result<ContentSettings> {
        self.client
            .get_content_settings(&self.org_id, &self.app_id)
            .await
    }

    /// Save the website settings. See [`CopepodClient::put_content_settings`].
    pub async fn put_settings(&self, update: &ContentSettingsUpdate) -> Result<ContentSettings> {
        self.client
            .put_content_settings(&self.org_id, &self.app_id, update)
            .await
    }

    /// Send a test event to the website. See [`CopepodClient::test_content_webhook`].
    pub async fn test_webhook(&self) -> Result<ContentWebhookTest> {
        self.client
            .test_content_webhook(&self.org_id, &self.app_id)
            .await
    }

    /// Mint a preview token for one entry. See [`CopepodClient::create_content_preview_token`].
    pub async fn preview_token(&self, entry_id: &str) -> Result<ContentPreviewToken> {
        self.client
            .create_content_preview_token(&self.org_id, &self.app_id, entry_id)
            .await
    }

    /// Live entries of a type. See [`CopepodClient::list_delivery_entries`].
    pub async fn delivery_list(
        &self,
        type_name: &str,
        query: &ContentDeliveryQuery,
    ) -> Result<ListResult<ContentDeliveryEntry>> {
        self.client
            .list_delivery_entries(&self.org_id, &self.app_id, type_name, query)
            .await
    }

    /// One live entry by slug. See [`CopepodClient::get_delivery_entry`].
    pub async fn delivery_get(
        &self,
        type_name: &str,
        slug: &str,
        options: &ContentDeliveryOptions,
    ) -> Result<ContentDeliveryEntry> {
        self.client
            .get_delivery_entry(&self.org_id, &self.app_id, type_name, slug, options)
            .await
    }

    /// The entry of a single page. See [`CopepodClient::get_delivery_single`].
    pub async fn delivery_single(
        &self,
        type_name: &str,
        options: &ContentDeliveryOptions,
    ) -> Result<ContentDeliveryEntry> {
        self.client
            .get_delivery_single(&self.org_id, &self.app_id, type_name, options)
            .await
    }

    /// Every live address. See [`CopepodClient::get_delivery_sitemap`].
    pub async fn sitemap(&self) -> Result<ItemsResponse<ContentSitemapItem>> {
        self.client
            .get_delivery_sitemap(&self.org_id, &self.app_id)
            .await
    }

    /// The full URL of a delivery media path. See [`CopepodClient::content_media_url`].
    pub fn media_url(&self, path: &str) -> Result<String> {
        self.client.content_media_url(path)
    }

    /// Markdown with its media paths made absolute. See
    /// [`CopepodClient::absolute_content_media`].
    pub fn absolute_media(&self, markdown: &str) -> String {
        self.client.absolute_content_media(markdown)
    }
}
