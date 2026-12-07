//! Share links: an owner or editor opens a Space, or one record of it, to
//! anyone holding the link's token. Management routes need an app-user
//! bearer token; the `shared/{token}` reads send **no credentials at all**
//! (the token in the path is the only one) and grant reading, never
//! membership.
//!
//! Errors on management: 404 `space_not_found` / `link_not_found`, 403
//! `insufficient_role`, 400 for a bad scope or expiry, 409 `share_link_limit`,
//! 429 `share_link_rate_limited`, 503 `share_links_upgrading`. Errors on a
//! shared read: 404 `link_not_found`, 410 `link_revoked` (also when the
//! link's creator is no longer owner or editor) / `link_expired`, 429
//! `link_rate_limited` (failed lookups from one address), a plain 404 without
//! code for a collection the link cannot read, 400 for a filter, sort or
//! `fields` naming hidden fields or for `expand`. Contract: copepod
//! `docs/api-integration-reference.md`, "Share links" (restored on main
//! 706c44f).

use reqwest::Method;
use serde_json::Value;

use super::spaces::{base, validate_id};
use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};
use crate::models::{
    CommentDecision, ItemsResponse, ListResult, ShareLinkCreate, ShareLinkIssued, ShareLinkScope,
    SharePermission, SharedComment, SharedCommentCreated, SharedLinkInfo, SharedRecordsQuery,
    SpaceComment, SpaceCommentDecided, SpaceCommentStatus, SpaceShareLink,
};

/// Longest token the server looks up.
const MAX_TOKEN_BYTES: usize = 256;

fn validate_expiry(expires_at: Option<&str>) -> Result<()> {
    if let Some(value) = expires_at {
        if chrono::DateTime::parse_from_rfc3339(value).is_err() {
            return Err(CopepodError::InvalidArgument(
                "expires_at must be an RFC 3339 timestamp".into(),
            ));
        }
    }
    Ok(())
}

fn validate_token(token: &str) -> Result<()> {
    // The server counts any lookup of an unknown token against the caller's
    // address, so a malformed one is never sent.
    if token.is_empty() || !token.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(CopepodError::InvalidArgument(
            "token must be ASCII letters and digits".into(),
        ));
    }
    if token.len() > MAX_TOKEN_BYTES {
        return Err(CopepodError::InvalidArgument("token is too long".into()));
    }
    Ok(())
}

impl CopepodClient {
    /// Make a share link (`POST spaces/{id}/share-links`, owner or editor).
    ///
    /// The token is returned once, in [`ShareLinkIssued`]. A record scope
    /// must name a record the caller can view in a space-scoped collection.
    pub async fn create_share_link(
        &self,
        org_id: &str,
        app_id: &str,
        space_id: &str,
        body: &ShareLinkCreate,
    ) -> Result<ShareLinkIssued> {
        validate_id("space_id", space_id)?;
        validate_expiry(body.expires_at.as_deref())?;
        if body.permission == SharePermission::Other {
            return Err(CopepodError::InvalidArgument(
                "permission must be read or comment".into(),
            ));
        }
        if let ShareLinkScope::Record {
            record_collection,
            record_id,
        } = &body.scope
        {
            validate_id("record_collection", record_collection)?;
            validate_id("record_id", record_id)?;
        }
        self.post(
            &route!("{base}/spaces/{space_id}/share-links", space_id; base = base(org_id, app_id)?),
            body,
        )
        .await
    }

    /// List a Space's unrevoked share links, never their tokens (owner or
    /// editor).
    pub async fn list_share_links(
        &self,
        org_id: &str,
        app_id: &str,
        space_id: &str,
    ) -> Result<Vec<SpaceShareLink>> {
        validate_id("space_id", space_id)?;
        let list: ItemsResponse<SpaceShareLink> = self
            .get(&route!("{base}/spaces/{space_id}/share-links", space_id; base = base(org_id, app_id)?))
            .await?;
        Ok(list.items)
    }

    /// Revoke a link (`DELETE share-links/{id}`, owner or editor). Its token
    /// answers 410 `link_revoked` from then on.
    pub async fn revoke_share_link(&self, org_id: &str, app_id: &str, link_id: &str) -> Result<()> {
        validate_id("link_id", link_id)?;
        self.delete(&route!("{base}/share-links/{link_id}", link_id; base = base(org_id, app_id)?))
            .await
    }

    /// Revoke a link and issue a new token with the same scope and
    /// permission (`POST share-links/{id}/rotate`, owner or editor).
    ///
    /// `expires_at` defaults to the old expiry while it lies ahead. The new
    /// link belongs to the caller, and a record scope is checked again as at
    /// creation. A link already rotated or revoked is 410 `link_revoked`.
    pub async fn rotate_share_link(
        &self,
        org_id: &str,
        app_id: &str,
        link_id: &str,
        expires_at: Option<&str>,
    ) -> Result<ShareLinkIssued> {
        validate_id("link_id", link_id)?;
        validate_expiry(expires_at)?;
        self.post(
            &route!("{base}/share-links/{link_id}/rotate", link_id; base = base(org_id, app_id)?),
            &serde_json::json!({ "expires_at": expires_at }),
        )
        .await
    }

    /// List records through a link, without any credentials
    /// (`GET shared/{token}/records/{collection}`).
    ///
    /// Hidden fields and `created_by` are stripped; a record link returns
    /// only its record. Filter, sort and `fields` may name only the
    /// collection's visible fields (else 400); `per_page` is at most 100.
    pub async fn list_shared_records(
        &self,
        org_id: &str,
        app_id: &str,
        token: &str,
        collection: &str,
        query: &SharedRecordsQuery,
    ) -> Result<ListResult<Value>> {
        validate_token(token)?;
        validate_id("collection", collection)?;
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(v) = &query.filter {
            params.push(("filter", v.clone()));
        }
        if let Some(v) = &query.sort {
            params.push(("sort", v.clone()));
        }
        if let Some(v) = &query.fields {
            params.push(("fields", v.clone()));
        }
        if let Some(v) = query.page {
            params.push(("page", v.to_string()));
        }
        if let Some(v) = query.per_page {
            params.push(("per_page", v.to_string()));
        }
        let path = route!("{base}/shared/{token}/records/{collection}", token, collection; base = base(org_id, app_id)?);
        self.get_public_with_query(&path, &params).await
    }

    /// Get one record through a link, without any credentials
    /// (`GET shared/{token}/records/{collection}/{id}`). A record link
    /// answers 404 for any other record.
    pub async fn get_shared_record(
        &self,
        org_id: &str,
        app_id: &str,
        token: &str,
        collection: &str,
        record_id: &str,
    ) -> Result<Value> {
        validate_token(token)?;
        validate_id("collection", collection)?;
        validate_id("record_id", record_id)?;
        self.get_public(&route!("{base}/shared/{token}/records/{collection}/{record_id}", token, collection, record_id; base = base(org_id, app_id)?))
        .await
    }

    /// What a link opens and at which level (`GET shared/{token}`, no
    /// credentials). 404 `share_link_not_found`, 429 `link_rate_limited`.
    pub async fn shared_link_info(
        &self,
        org_id: &str,
        app_id: &str,
        token: &str,
    ) -> Result<SharedLinkInfo> {
        validate_token(token)?;
        self.get_public(&route!("{base}/shared/{token}", token; base = base(org_id, app_id)?))
            .await
    }

    /// Approved comments on a record through a link, oldest first (no
    /// credentials).
    pub async fn list_shared_comments(
        &self,
        org_id: &str,
        app_id: &str,
        token: &str,
        collection: &str,
        record_id: &str,
    ) -> Result<Vec<SharedComment>> {
        validate_token(token)?;
        validate_id("collection", collection)?;
        validate_id("record_id", record_id)?;
        let list: ItemsResponse<SharedComment> = self
            .get_public(&route!("{base}/shared/{token}/records/{collection}/{record_id}/comments", token, collection, record_id; base = base(org_id, app_id)?))
            .await?;
        Ok(list.items)
    }

    /// Leave a comment through a `comment` link
    /// (`POST shared/{token}/records/{collection}/{id}/comments`).
    ///
    /// Sends the app API key when the client has one (never a bearer) and
    /// `client_ip` only when given; **an API-key caller must pass `client_ip`**
    /// (the server answers 422 `comment_invalid` without it). With a key the
    /// answer carries the `notify` block. `author_name` is omitted when
    /// `None`. Errors: 401 (key of another app or without `records:write`),
    /// 403 `link_read_only`, 404 `share_link_not_found`, 413 (body over 8 KB),
    /// 422 `comment_invalid`, 429 `comment_rate_limited` /
    /// `comment_queue_full` / `link_rate_limited`, 503 `comment_unavailable`.
    #[allow(clippy::too_many_arguments)]
    pub async fn create_shared_comment(
        &self,
        org_id: &str,
        app_id: &str,
        token: &str,
        collection: &str,
        record_id: &str,
        author_name: Option<&str>,
        body: &str,
        client_ip: Option<std::net::IpAddr>,
    ) -> Result<SharedCommentCreated> {
        validate_token(token)?;
        validate_id("collection", collection)?;
        validate_id("record_id", record_id)?;
        let mut payload = serde_json::json!({ "body": body });
        if let Some(name) = author_name {
            payload["author_name"] = Value::String(name.to_owned());
        }
        if let Some(ip) = client_ip {
            payload["client_ip"] = Value::String(ip.to_string());
        }
        let path = route!("{base}/shared/{token}/records/{collection}/{record_id}/comments", token, collection, record_id; base = base(org_id, app_id)?);
        let builder = if self.api_key.is_some() {
            self.api_key_request(Method::POST, &path)?
        } else {
            self.request(Method::POST, &path)
        };
        let response = builder.json(&payload).send().await?;
        CopepodClient::handle_response_pub(response).await
    }

    /// A Space's comments for a member (`GET spaces/{id}/comments`).
    /// `record_id` is sent only when given; `status` only accepts `Approved`
    /// or `Pending` (the server refuses any other with an uncoded 400, so the
    /// SDK returns `InvalidArgument` before the call). The server also takes
    /// a `limit` (default and maximum 200) that this method does not expose.
    /// 403 `insufficient_role`, 404 `space_not_found`.
    pub async fn list_space_comments(
        &self,
        org_id: &str,
        app_id: &str,
        space_id: &str,
        record_id: Option<&str>,
        status: Option<SpaceCommentStatus>,
    ) -> Result<Vec<SpaceComment>> {
        validate_id("space_id", space_id)?;
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(id) = record_id {
            validate_id("record_id", id)?;
            params.push(("record_id", id.to_owned()));
        }
        if let Some(status) = status {
            let wire = match status {
                SpaceCommentStatus::Pending => "pending",
                SpaceCommentStatus::Approved => "approved",
                SpaceCommentStatus::Rejected
                | SpaceCommentStatus::Removed
                | SpaceCommentStatus::Other => {
                    return Err(CopepodError::InvalidArgument(
                        "status must be approved or pending".into(),
                    ))
                }
            };
            params.push(("status", wire.to_owned()));
        }
        let response = self
            .auth_request(
                Method::GET,
                &route!("{base}/spaces/{space_id}/comments", space_id; base = base(org_id, app_id)?),
            )
            .await?
            .query(&params)
            .send()
            .await?;
        let list: ItemsResponse<SpaceComment> =
            CopepodClient::handle_response_pub(response).await?;
        Ok(list.items)
    }

    /// An owner's decision on a comment
    /// (`POST spaces/{id}/comments/{comment_id}/decision`). 403
    /// `insufficient_role`; a comment already decided answers a plain 409
    /// **without a code**.
    pub async fn decide_space_comment(
        &self,
        org_id: &str,
        app_id: &str,
        space_id: &str,
        comment_id: &str,
        decision: CommentDecision,
    ) -> Result<SpaceCommentDecided> {
        validate_id("space_id", space_id)?;
        validate_id("comment_id", comment_id)?;
        self.post(
            &route!("{base}/spaces/{space_id}/comments/{comment_id}/decision", space_id, comment_id; base = base(org_id, app_id)?),
            &serde_json::json!({ "decision": decision }),
        )
        .await
    }
}
