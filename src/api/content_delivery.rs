//! Content delivery and preview (copepod `docs/api-integration-reference.md`, "Content").
//! Delivery routes work without credentials for public types; a key or session is sent when
//! the client has one, and a wrong one is 401 even for public types.

use reqwest::header::HeaderValue;
use reqwest::{Method, RequestBuilder};
use serde_json::json;

use super::content::content_base;
use crate::api::path::{route, seg};
use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};
use crate::models::{
    ContentDeliveryEntry, ContentDeliveryOptions, ContentDeliveryQuery, ContentPreviewToken,
    ContentSitemapItem, ItemsResponse, ListResult,
};

/// Search text the server accepts: shorter patterns would scan the whole table for nothing.
const SEARCH_CHARS: std::ops::RangeInclusive<usize> = 3..=100;

fn invalid<T>(message: &str) -> Result<T> {
    Err(CopepodError::InvalidArgument(message.into()))
}

fn delivery_base(org_id: &str, app_id: &str) -> Result<String> {
    Ok(route!("{base}/delivery"; base = content_base(org_id, app_id)?))
}

/// The parameters a list of names becomes: comma-joined, absent when empty.
fn names(name: &'static str, values: &[String]) -> Option<(&'static str, String)> {
    (!values.is_empty()).then(|| (name, values.join(",")))
}

fn list_params(query: &ContentDeliveryQuery) -> Result<Vec<(&'static str, String)>> {
    if query.per_page.is_some_and(|n| n > 100) {
        return invalid("per_page must be at most 100");
    }
    if query
        .q
        .as_ref()
        .is_some_and(|q| !SEARCH_CHARS.contains(&q.chars().count()))
    {
        return invalid("q must be 3 to 100 characters");
    }
    let singles = [
        ("filter", query.filter.clone()),
        ("sort", query.sort.clone()),
        ("q", query.q.clone()),
        ("page", query.page.map(|n| n.to_string())),
        ("per_page", query.per_page.map(|n| n.to_string())),
    ];
    let mut params: Vec<_> = singles
        .into_iter()
        .filter_map(|(name, value)| Some((name, value?)))
        .collect();
    params.extend(names("fields", &query.fields));
    params.extend(names("expand", &query.expand));
    Ok(params)
}

fn with_params(request: RequestBuilder, params: &[(&str, String)]) -> RequestBuilder {
    if params.is_empty() {
        return request;
    }
    request.query(params)
}

/// Add `X-Content-Preview`, marked sensitive so it never appears in logs.
fn with_preview(request: RequestBuilder, token: Option<&str>) -> Result<RequestBuilder> {
    let Some(token) = token else {
        return Ok(request);
    };
    let mut value = HeaderValue::from_str(token).map_err(|_| {
        CopepodError::InvalidArgument("preview token is not a valid header value".into())
    })?;
    value.set_sensitive(true);
    Ok(request.header("X-Content-Preview", value))
}

/// Whether `path` is `/api/platform/orgs/{org}/apps/{app}/content/delivery/media/…`, with
/// nothing the URL parser would read as another route (dot segments, `\`, control
/// characters, surrounding whitespace).
fn is_media_path(path: &str) -> bool {
    if path != path.trim() || path.chars().any(|c| c.is_control() || c == '\\') {
        return false;
    }
    let route = path.split(['?', '#']).next().unwrap_or_default();
    let parts: Vec<&str> = route.split('/').collect();
    let dotted = parts.iter().any(|part| {
        let plain = part.to_ascii_lowercase().replace("%2e", ".");
        plain == "." || plain == ".."
    });
    match parts.as_slice() {
        ["", "api", "platform", "orgs", org, "apps", app, "content", "delivery", "media", file @ ..] => {
            !dotted
                && !org.is_empty()
                && !app.is_empty()
                && !file.is_empty()
                && file.iter().all(|part| !part.is_empty())
        }
        _ => false,
    }
}

impl CopepodClient {
    /// Live entries of a collection type (`GET …/content/delivery/{type}`).
    ///
    /// No credentials are needed for a public type; a private one needs `content:read`.
    /// `per_page` is at most 100. Errors: 404 `content_not_found` (unknown type, a private
    /// type without a key, or a single page), 400 `content_bad_query`.
    pub async fn list_delivery_entries(
        &self,
        org_id: &str,
        app_id: &str,
        type_name: &str,
        query: &ContentDeliveryQuery,
    ) -> Result<ListResult<ContentDeliveryEntry>> {
        let path = route!(
            "{base}/{type_name}",
            type_name;
            base = delivery_base(org_id, app_id)?
        );
        let params = list_params(query)?;
        let request = self.delivery_request(Method::GET, &path).await?;
        let request = with_params(request, &params);
        CopepodClient::handle_response_pub(request.send().await?).await
    }

    /// One live entry by slug (`GET …/content/delivery/{type}/{slug}`).
    ///
    /// An old slug answers 308 and the SDK follows it, so compare the answer's `slug` with
    /// the one you asked for: when they differ, send your visitor to the answer's `path`. A
    /// client built with [`crate::CopepodClientBuilder::http_client`] that does not follow
    /// redirects gets an `Api` error with status 308 instead.
    ///
    /// With `options.preview_token` the answer is that entry's draft. The server accepts the
    /// token only from an organisation admin's session or a key with `content:read` and
    /// `content:preview`; from anyone else, or altered, expired or made for another app, it
    /// answers 401 `content_preview_invalid`, never the live entry.
    ///
    /// The slug must be one path segment. Errors: 404 `content_not_found`.
    pub async fn get_delivery_entry(
        &self,
        org_id: &str,
        app_id: &str,
        type_name: &str,
        slug: &str,
        options: &ContentDeliveryOptions,
    ) -> Result<ContentDeliveryEntry> {
        let path = route!(
            "{base}/{type_name}/{slug}",
            type_name,
            slug;
            base = delivery_base(org_id, app_id)?
        );
        self.delivery_entry(&path, options).await
    }

    /// The entry of a single page (`GET …/content/delivery/single/{type}`).
    ///
    /// Credentials and preview as for [`CopepodClient::get_delivery_entry`]. Errors: 404
    /// `content_not_found`, 401 `content_preview_invalid`.
    pub async fn get_delivery_single(
        &self,
        org_id: &str,
        app_id: &str,
        type_name: &str,
        options: &ContentDeliveryOptions,
    ) -> Result<ContentDeliveryEntry> {
        let path = route!(
            "{base}/single/{type_name}",
            type_name;
            base = delivery_base(org_id, app_id)?
        );
        self.delivery_entry(&path, options).await
    }

    async fn delivery_entry(
        &self,
        path: &str,
        options: &ContentDeliveryOptions,
    ) -> Result<ContentDeliveryEntry> {
        let params: Vec<_> = [
            names("fields", &options.fields),
            names("expand", &options.expand),
        ]
        .into_iter()
        .flatten()
        .collect();
        if options.preview_token.is_some()
            && !self.has_dashboard_session().await
            && self.api_key.is_none()
        {
            return Err(CopepodError::Auth(
                "a preview token needs an API key or a dashboard session".into(),
            ));
        }
        let request = self.delivery_request(Method::GET, path).await?;
        let request = with_params(request, &params);
        let request = with_preview(request, options.preview_token.as_deref())?;
        CopepodClient::handle_response_pub(request.send().await?).await
    }

    /// Every live address (`GET …/content/delivery/sitemap`): public types for visitors,
    /// every type with a `content:read` key. Only types with a path are listed.
    pub async fn get_delivery_sitemap(
        &self,
        org_id: &str,
        app_id: &str,
    ) -> Result<ItemsResponse<ContentSitemapItem>> {
        let path = format!("{}/sitemap", delivery_base(org_id, app_id)?);
        let request = self.delivery_request(Method::GET, &path).await?;
        CopepodClient::handle_response_pub(request.send().await?).await
    }

    /// Mint a 30-minute preview token for one entry
    /// (`POST …/content/preview-tokens`, `content:write`). The answer's `url` opens the
    /// website's preview page.
    ///
    /// Errors: 404 `content_entry_not_found`, 409 `content_no_site_url` when the website
    /// address is not set.
    pub async fn create_content_preview_token(
        &self,
        org_id: &str,
        app_id: &str,
        entry_id: &str,
    ) -> Result<ContentPreviewToken> {
        let path = format!("{}/preview-tokens", content_base(org_id, app_id)?);
        let body = json!({ "entry_id": seg("entry_id", entry_id)? });
        self.content_json(Method::POST, &path, Some(&body)).await
    }

    /// The full URL of a media path from a delivery answer (`data.cover.url`, or a link in
    /// Markdown), on this client's base URL. Sends nothing.
    ///
    /// Refuses anything that is not a content media path, so it cannot be used to build a
    /// URL to another route.
    pub fn content_media_url(&self, path: &str) -> Result<String> {
        if !is_media_path(path) {
            return invalid("not a content media path");
        }
        Ok(self
            .base_url
            .join(path.trim_start_matches('/'))?
            .to_string())
    }

    /// Markdown from a delivery answer with every content media path in a link target made
    /// absolute. Everything else is left as it is. Sends nothing.
    pub fn absolute_content_media(&self, markdown: &str) -> String {
        const OPEN: &str = "(/api/platform/orgs/";
        let mut out = String::with_capacity(markdown.len());
        let mut rest = markdown;
        while let Some(at) = rest.find(OPEN) {
            let (before, tail) = rest.split_at(at + 1);
            let end = tail
                .find(|c: char| c == ')' || c.is_whitespace())
                .unwrap_or(tail.len());
            let (target, after) = tail.split_at(end);
            out.push_str(before);
            match self.content_media_url(target) {
                Ok(url) => out.push_str(&url),
                Err(_) => out.push_str(target),
            }
            rest = after;
        }
        out.push_str(rest);
        out
    }
}
