//! Writers, publishers, invitations and review of content entries (copepod
//! `docs/api-integration-reference.md`, "Content"; task 70).
//!
//! A writer writes drafts and sends them in; a publisher also publishes and sends drafts back.
//! The member routes need `content:manage` (an organisation admin's session or an API key).
//! [`CopepodClient::accept_content_invite`] and [`CopepodClient::my_content_apps`] are for the
//! invited person and need a dashboard sign-in.
//!
//! None of the review calls is retried by the SDK: after a lost answer, read the entry first.

use reqwest::Method;
use serde_json::json;

use super::content::{content_base, entry_path};
use super::email::looks_like_email_address;
use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};
use crate::models::{
    ContentApp, ContentEntry, ContentInvite, ContentInviteAccepted, ContentMember,
    ContentMemberList, ContentMemberRole, ItemsResponse,
};

/// The role as the server takes it; a role this SDK does not know is never sent.
fn member_role(role: ContentMemberRole) -> Result<&'static str> {
    match role {
        ContentMemberRole::Writer => Ok("writer"),
        ContentMemberRole::Publisher => Ok("publisher"),
        ContentMemberRole::Unknown => Err(CopepodError::InvalidArgument(
            "role must be writer or publisher".into(),
        )),
    }
}

fn members_path(org_id: &str, app_id: &str) -> Result<String> {
    Ok(route!("{base}/members"; base = content_base(org_id, app_id)?))
}

fn member_path(org_id: &str, app_id: &str, user_id: &str) -> Result<String> {
    Ok(route!(
        "{base}/{user_id}",
        user_id;
        base = members_path(org_id, app_id)?
    ))
}

impl CopepodClient {
    /// List the people who write for an app and the invitations still waiting
    /// (`GET …/content/members`, `content:manage`).
    pub async fn list_content_members(
        &self,
        org_id: &str,
        app_id: &str,
    ) -> Result<ContentMemberList> {
        let path = members_path(org_id, app_id)?;
        self.content_json(Method::GET, &path, None::<&()>).await
    }

    /// Invite a person by email (`POST …/content/members/invites`, `content:manage`).
    ///
    /// The invitation mails a link that works for 7 days; the answer never holds the token. The
    /// person needs a Copepod account with that email. Errors: 409 `content_member_exists`.
    pub async fn invite_content_member(
        &self,
        org_id: &str,
        app_id: &str,
        email: &str,
        role: ContentMemberRole,
    ) -> Result<ContentInvite> {
        let path = format!("{}/invites", members_path(org_id, app_id)?);
        if !looks_like_email_address(email) {
            return Err(CopepodError::InvalidArgument(
                "email must be an email address".into(),
            ));
        }
        let body = json!({ "email": email, "role": member_role(role)? });
        self.content_json(Method::POST, &path, Some(&body)).await
    }

    /// Cancel an invitation that has not been accepted
    /// (`DELETE …/content/members/invites/{id}`, `content:manage`).
    pub async fn revoke_content_invite(
        &self,
        org_id: &str,
        app_id: &str,
        invite_id: &str,
    ) -> Result<()> {
        let path = route!(
            "{base}/invites/{invite_id}",
            invite_id;
            base = members_path(org_id, app_id)?
        );
        let request = self.content_request(Method::DELETE, &path).await?;
        CopepodClient::handle_empty_response(request.send().await?).await
    }

    /// Make a person a writer or a publisher
    /// (`PATCH …/content/members/{user_id}`, `content:manage`).
    pub async fn set_content_member_role(
        &self,
        org_id: &str,
        app_id: &str,
        user_id: &str,
        role: ContentMemberRole,
    ) -> Result<ContentMember> {
        let path = member_path(org_id, app_id, user_id)?;
        let body = json!({ "role": member_role(role)? });
        self.content_json(Method::PATCH, &path, Some(&body)).await
    }

    /// Take a person's access to the app's content away at once
    /// (`DELETE …/content/members/{user_id}`, `content:manage`).
    pub async fn remove_content_member(
        &self,
        org_id: &str,
        app_id: &str,
        user_id: &str,
    ) -> Result<()> {
        let path = member_path(org_id, app_id, user_id)?;
        let request = self.content_request(Method::DELETE, &path).await?;
        CopepodClient::handle_empty_response(request.send().await?).await
    }

    /// Accept an invitation with the token from the email
    /// (`POST /api/platform/content-invites/{token}/accept`).
    ///
    /// Needs the dashboard sign-in of the invited email address; an API key or an app user will
    /// not do (`CopepodError::Auth`, nothing sent). Errors: 400 `content_invite_invalid`
    /// (unknown, used, cancelled or expired), 403 `content_invite_wrong_account`.
    pub async fn accept_content_invite(&self, token: &str) -> Result<ContentInviteAccepted> {
        let path = route!("api/platform/content-invites/{token}/accept", token);
        let request = self.dashboard_request(Method::POST, &path).await?;
        CopepodClient::handle_response_pub(request.send().await?).await
    }

    /// The apps whose content the signed-in person writes for
    /// (`GET /api/platform/me/content-apps`). Needs a dashboard sign-in.
    pub async fn my_content_apps(&self) -> Result<ItemsResponse<ContentApp>> {
        let request = self
            .dashboard_request(Method::GET, "api/platform/me/content-apps")
            .await?;
        CopepodClient::handle_response_pub(request.send().await?).await
    }

    /// Send a draft in for review (`POST …/content/entries/{id}/submit`, `content:write`).
    ///
    /// `rev` is the revision you read; `note` tells the publisher something (may be empty).
    /// Errors: 409 `content_revision_conflict` or `content_nothing_to_publish`.
    pub async fn submit_content_entry(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
        rev: i64,
        note: &str,
    ) -> Result<ContentEntry> {
        let path = format!("{}/submit", entry_path(org_id, app_id, entry_id)?);
        let body = json!({ "rev": rev, "note": note });
        self.content_json(Method::POST, &path, Some(&body)).await
    }

    /// Send a submitted draft back to its writer with a note
    /// (`POST …/content/entries/{id}/send-back`, `content:publish`).
    ///
    /// Errors: 409 `content_revision_conflict` or `content_not_in_review`.
    pub async fn send_back_content_entry(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
        rev: i64,
        note: &str,
    ) -> Result<ContentEntry> {
        let path = format!("{}/send-back", entry_path(org_id, app_id, entry_id)?);
        let body = json!({ "rev": rev, "note": note });
        self.content_json(Method::POST, &path, Some(&body)).await
    }

    /// A request that needs the dashboard session's bearer token: never the API key.
    async fn dashboard_request(
        &self,
        method: Method,
        path: &str,
    ) -> Result<reqwest::RequestBuilder> {
        if !self.has_dashboard_session().await {
            return Err(CopepodError::Auth(
                "sign in to the dashboard to use content as a writer".into(),
            ));
        }
        self.auth_request(method, path).await
    }
}
