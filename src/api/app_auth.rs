use crate::api::path::route;
use crate::auth::TokenPair;
use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};
use crate::models::auth::{AppLoginResult, AuthResponse, MfaChallenge};
use crate::models::{AccountErased, AppRegisterResponse, UpdateMeRequest};

/// Client-side locale check mirroring the server's `normalize_locale` shape
/// rule: lower-cased, `_` read as `-`, a 2–3 letter language subtag and at most
/// one 2–8 character alphanumeric region subtag, at most 35 characters.
fn validate_locale(locale: &str) -> Result<()> {
    let norm = locale.to_ascii_lowercase().replace('_', "-");
    let mut subtags = norm.splitn(2, '-');
    let language = subtags.next().unwrap_or_default();
    let region = subtags.next();
    let language_ok =
        (2..=3).contains(&language.len()) && language.bytes().all(|b| b.is_ascii_lowercase());
    let region_ok = match region {
        None => true,
        Some(region) => {
            (2..=8).contains(&region.len())
                && region
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        }
    };
    if norm.len() <= 35 && language_ok && region_ok {
        Ok(())
    } else {
        Err(CopepodError::InvalidArgument(format!(
            "invalid locale: {locale}"
        )))
    }
}

/// Validate `locale` when present and add it to a request body.
fn locale_json_body(locale: Option<&str>, base: serde_json::Value) -> Result<serde_json::Value> {
    let mut body = base;
    if let Some(locale) = locale {
        validate_locale(locale)?;
        body["locale"] = serde_json::Value::String(locale.to_string());
    }
    Ok(body)
}

impl CopepodClient {
    /// Log in as an app user. Returns MFA challenge if 2FA is enabled.
    pub async fn app_login(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        identity: &str,
        password: &str,
    ) -> Result<AppLoginResult> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/auth-with-password",
            org_id,
            app_id,
            collection
        );
        let body = serde_json::json!({ "identity": identity, "password": password });
        let raw: serde_json::Value = self.post_raw(&path, &body).await?;

        // Check if the response is an MFA challenge
        if raw
            .get("mfa_required")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            let challenge: MfaChallenge =
                serde_json::from_value(raw).map_err(crate::error::CopepodError::Deserialize)?;
            return Ok(AppLoginResult::MfaRequired(challenge));
        }

        let resp: AuthResponse =
            serde_json::from_value(raw).map_err(crate::error::CopepodError::Deserialize)?;
        self.token_store
            .set_app_session(TokenPair {
                token: resp.token.clone(),
                refresh_token: resp.refresh_token.clone(),
                expires_at: None,
            })
            .await;
        Ok(AppLoginResult::Success(resp))
    }

    /// Register a new app user.
    ///
    /// `body` is typically an [`AppRegisterRequest`](crate::AppRegisterRequest).
    /// The server answers with `token`, `refresh_token`, the created `record`
    /// and the no-card `trial` it started, if any. A `locale` in the body (the
    /// language of the user's auth mails) is validated client-side and
    /// refused with [`CopepodError::InvalidArgument`] when it does not look
    /// like a BCP 47 tag before any request.
    pub async fn app_register(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        body: &impl serde::Serialize,
    ) -> Result<AppRegisterResponse> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/register",
            org_id,
            app_id,
            collection
        );
        let body = serde_json::to_value(body)?;
        if let Some(locale) = body.get("locale").and_then(|v| v.as_str()) {
            validate_locale(locale)?;
        }
        self.post(&path, &body).await
    }

    /// Refresh the app user token.
    pub async fn app_refresh(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
    ) -> Result<AuthResponse> {
        let pair = self
            .token_store
            .get()
            .await
            .ok_or_else(|| crate::error::CopepodError::Auth("No token to refresh".into()))?;

        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/auth-refresh",
            org_id,
            app_id,
            collection
        );
        let body = serde_json::json!({ "refresh_token": pair.refresh_token });
        let resp: AuthResponse = self.post(&path, &body).await?;
        self.token_store
            .set_app_session(TokenPair {
                token: resp.token.clone(),
                refresh_token: resp.refresh_token.clone(),
                expires_at: None,
            })
            .await;
        Ok(resp)
    }

    /// Request email verification for an app user.
    pub async fn request_verification(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        email: &str,
    ) -> Result<()> {
        self.request_verification_with_locale(org_id, app_id, collection, email, None)
            .await
    }

    /// Request email verification for an app user, in one language for that
    /// mail only (`locale` is never stored on the user). An invalid locale is
    /// refused with [`CopepodError::InvalidArgument`] before any request.
    pub async fn request_verification_with_locale(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        email: &str,
        locale: Option<&str>,
    ) -> Result<()> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/request-verification",
            org_id,
            app_id,
            collection
        );
        let body = locale_json_body(locale, serde_json::json!({ "email": email }))?;
        self.post_empty(&path, &body).await
    }

    /// Confirm email verification for an app user.
    pub async fn confirm_verification(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        token: &str,
    ) -> Result<()> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/confirm-verification",
            org_id,
            app_id,
            collection
        );
        let body = serde_json::json!({ "token": token });
        self.post_empty(&path, &body).await
    }

    /// Request a password reset for an app user.
    pub async fn request_password_reset(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        email: &str,
    ) -> Result<()> {
        self.request_password_reset_with_locale(org_id, app_id, collection, email, None)
            .await
    }

    /// Request a password reset for an app user, in one language for that
    /// mail only (`locale` is never stored on the user). An invalid locale is
    /// refused with [`CopepodError::InvalidArgument`] before any request.
    pub async fn request_password_reset_with_locale(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        email: &str,
        locale: Option<&str>,
    ) -> Result<()> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/request-password-reset",
            org_id,
            app_id,
            collection
        );
        let body = locale_json_body(locale, serde_json::json!({ "email": email }))?;
        self.post_empty(&path, &body).await
    }

    /// Confirm a password reset for an app user.
    pub async fn confirm_password_reset(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        token: &str,
        password: &str,
    ) -> Result<()> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/confirm-password-reset",
            org_id,
            app_id,
            collection
        );
        let body = serde_json::json!({ "token": token, "password": password });
        self.post_empty(&path, &body).await
    }

    /// Request an email change for an app user.
    pub async fn request_email_change(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        new_email: &str,
    ) -> Result<()> {
        self.request_email_change_with_locale(org_id, app_id, collection, new_email, None)
            .await
    }

    /// Request an email change for an app user, in one language for that
    /// mail only (`locale` is never stored on the user). An invalid locale is
    /// refused with [`CopepodError::InvalidArgument`] before any request.
    pub async fn request_email_change_with_locale(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        new_email: &str,
        locale: Option<&str>,
    ) -> Result<()> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/request-email-change",
            org_id,
            app_id,
            collection
        );
        let body = locale_json_body(locale, serde_json::json!({ "new_email": new_email }))?;
        self.post_empty(&path, &body).await
    }

    /// Request a magic-link sign-in mail for an app user
    /// (`POST .../auth/{collection}/magic-link`). `locale` sets the language of
    /// that one mail only and is never stored on the user; an invalid locale is
    /// refused with [`CopepodError::InvalidArgument`] before any request.
    pub async fn request_magic_link(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        email: &str,
        locale: Option<&str>,
    ) -> Result<()> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/magic-link",
            org_id,
            app_id,
            collection
        );
        let body = locale_json_body(locale, serde_json::json!({ "email": email }))?;
        self.post_empty(&path, &body).await
    }

    /// Update the current app user's own auth record
    /// (`PATCH .../auth/{collection}/me`, app-user bearer). Today the only
    /// writable field is `locale`, the language of the user's auth mails; an
    /// invalid locale is refused with [`CopepodError::InvalidArgument`] before
    /// any request, and a syntactically fine tag the server still refuses
    /// answers `422 invalid_locale`. The answer is the updated record.
    pub async fn update_me(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        body: &UpdateMeRequest,
    ) -> Result<serde_json::Value> {
        if let Some(locale) = &body.locale {
            validate_locale(locale)?;
        }
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/me",
            org_id,
            app_id,
            collection
        );
        self.patch(&path, body).await
    }

    /// Confirm an email change for an app user.
    pub async fn confirm_email_change(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        token: &str,
    ) -> Result<()> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/confirm-email-change",
            org_id,
            app_id,
            collection
        );
        let body = serde_json::json!({ "token": token });
        self.post_empty(&path, &body).await
    }

    /// Enroll in MFA for an app user.
    pub async fn app_mfa_enroll(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
    ) -> Result<crate::models::auth::MfaEnrollResponse> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/mfa/enroll",
            org_id,
            app_id,
            collection
        );
        self.post(&path, &serde_json::json!({})).await
    }

    /// Confirm MFA enrollment for an app user.
    pub async fn app_mfa_confirm_enroll(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        code: &str,
    ) -> Result<()> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/mfa/confirm-enroll",
            org_id,
            app_id,
            collection
        );
        let body = serde_json::json!({ "code": code });
        self.post_empty(&path, &body).await
    }

    /// Disable MFA for an app user.
    pub async fn app_mfa_disable(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        code: &str,
    ) -> Result<()> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/mfa/disable",
            org_id,
            app_id,
            collection
        );
        let body = serde_json::json!({ "code": code });
        self.post_empty(&path, &body).await
    }

    /// Verify MFA code during app user login.
    pub async fn app_mfa_verify(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        mfa_token: &str,
        code: &str,
    ) -> Result<AuthResponse> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/mfa/verify",
            org_id,
            app_id,
            collection
        );
        let body = serde_json::json!({ "mfa_token": mfa_token, "code": code });
        self.post(&path, &body).await
    }

    /// Use a recovery code for MFA during app user login.
    pub async fn app_mfa_recovery(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        mfa_token: &str,
        recovery_code: &str,
    ) -> Result<AuthResponse> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/mfa/recovery",
            org_id,
            app_id,
            collection
        );
        let body = serde_json::json!({ "mfa_token": mfa_token, "recovery_code": recovery_code });
        self.post(&path, &body).await
    }

    /// `POST .../auth/{collection}/erase`: permanently erase the account an `erasure_token`
    /// was issued for (see `CopepodError::account_suspended_details`).
    ///
    /// Sends neither `Authorization` nor `X-API-Key`: the token in the body is the only
    /// credential. It is single use and valid 10 minutes. Errors: 401 bad, expired, reused or
    /// other-app token (`is_erasure_token_invalid`); 503 `billing_cancellation_failed` (nothing
    /// erased; the token is already consumed, so sign in again for a fresh one and repeat, which is safe)
    /// and 503 `trust_upgrading`.
    pub async fn app_erase_account(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        erasure_token: &str,
    ) -> Result<AccountErased> {
        if erasure_token.trim().is_empty() {
            return Err(crate::error::CopepodError::InvalidArgument(
                "erasure_token is required".into(),
            ));
        }
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/erase",
            org_id,
            app_id,
            collection
        );
        let body = serde_json::json!({ "erasure_token": erasure_token, "confirm": true });
        self.post_public(&path, &body).await
    }

    /// Set password for an app user (admin).
    pub async fn admin_set_password(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        user_id: &str,
        password: &str,
    ) -> Result<serde_json::Value> {
        let path = route!(
            "api/platform/orgs/{org_id}/apps/{app_id}/auth/{collection}/{user_id}/set-password",
            org_id,
            app_id,
            collection,
            user_id
        );
        let body = serde_json::json!({ "password": password });
        self.post(&path, &body).await
    }
}
