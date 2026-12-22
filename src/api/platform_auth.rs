use serde_json::Value;

use crate::auth::TokenPair;
use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};
use crate::models::auth::{AuthResponse, MfaChallenge};

impl CopepodClient {
    /// Log in with email and password. Stores tokens automatically.
    ///
    /// An account with MFA on answers [`CopepodError::MfaRequired`]: pass the challenge's
    /// `mfa_token` to [`Self::mfa_verify`] or [`Self::mfa_recovery`].
    pub async fn login(&self, email: &str, password: &str) -> Result<AuthResponse> {
        let body = serde_json::json!({ "email": email, "password": password });
        let raw: Value = self.post("api/platform/auth/login", &body).await?;
        if raw["mfa_required"] == true {
            let challenge: MfaChallenge = serde_json::from_value(raw)?;
            return Err(CopepodError::MfaRequired(challenge));
        }
        let resp: AuthResponse = serde_json::from_value(raw)?;
        self.token_store
            .set(TokenPair {
                token: resp.token.clone(),
                refresh_token: resp.refresh_token.clone(),
                expires_at: None,
            })
            .await;
        Ok(resp)
    }

    /// Refresh the current access token using the stored refresh token.
    pub async fn refresh(&self) -> Result<AuthResponse> {
        let pair = self
            .token_store
            .get()
            .await
            .ok_or_else(|| crate::error::CopepodError::Auth("No token to refresh".into()))?;

        let body = serde_json::json!({ "refresh_token": pair.refresh_token });
        let resp: AuthResponse = self.post("api/platform/auth/refresh", &body).await?;
        self.token_store
            .set(TokenPair {
                token: resp.token.clone(),
                refresh_token: resp.refresh_token.clone(),
                expires_at: None,
            })
            .await;
        Ok(resp)
    }

    /// Log out and clear the token store.
    pub async fn logout(&self) -> Result<()> {
        let _ = self
            .post_empty("api/platform/auth/logout", &serde_json::json!({}))
            .await;
        self.token_store.clear().await;
        Ok(())
    }

    /// Verify an MFA code during login.
    pub async fn mfa_verify(&self, mfa_token: &str, code: &str) -> Result<AuthResponse> {
        let body = serde_json::json!({ "mfa_token": mfa_token, "code": code });
        let resp: AuthResponse = self.post("api/platform/auth/mfa/verify", &body).await?;
        self.token_store
            .set(TokenPair {
                token: resp.token.clone(),
                refresh_token: resp.refresh_token.clone(),
                expires_at: None,
            })
            .await;
        Ok(resp)
    }

    /// Start MFA setup: the same as [`Self::mfa_enroll`].
    #[deprecated(note = "the server has no `auth/mfa/setup`; use `mfa_enroll`")]
    pub async fn mfa_setup(&self) -> Result<Value> {
        self.mfa_enroll().await
    }

    /// Enable MFA with a TOTP code: the same as [`Self::mfa_confirm_enroll`].
    #[deprecated(note = "the server has no `auth/mfa/enable`; use `mfa_confirm_enroll`")]
    pub async fn mfa_enable(&self, code: &str) -> Result<()> {
        self.mfa_confirm_enroll(code).await.map(|_| ())
    }

    /// Disable MFA with a TOTP code.
    pub async fn mfa_disable(&self, code: &str) -> Result<()> {
        let body = serde_json::json!({ "code": code });
        self.post_empty("api/platform/auth/mfa/disable", &body)
            .await
    }

    /// Use a recovery code for MFA during platform login.
    pub async fn mfa_recovery(&self, mfa_token: &str, recovery_code: &str) -> Result<AuthResponse> {
        let body = serde_json::json!({ "mfa_token": mfa_token, "recovery_code": recovery_code });
        let resp: AuthResponse = self.post("api/platform/auth/mfa/recovery", &body).await?;
        self.token_store
            .set(TokenPair {
                token: resp.token.clone(),
                refresh_token: resp.refresh_token.clone(),
                expires_at: None,
            })
            .await;
        Ok(resp)
    }

    /// Get the current authenticated user.
    pub async fn get_me(&self) -> Result<Value> {
        self.get("api/platform/auth/me").await
    }

    /// Check if initial setup has been completed.
    pub async fn setup_status(&self) -> Result<Value> {
        self.get("api/platform/auth/setup-status").await
    }

    /// Perform initial platform setup (create first admin user).
    pub async fn setup(&self, body: &impl serde::Serialize) -> Result<AuthResponse> {
        self.post("api/platform/auth/setup", body).await
    }

    /// Enroll in MFA (platform user). Answers `{qr_svg, totp_uri, recovery_codes}`; MFA is on
    /// after [`Self::mfa_confirm_enroll`].
    pub async fn mfa_enroll(&self) -> Result<Value> {
        self.post("api/platform/auth/mfa/enroll", &serde_json::json!({}))
            .await
    }

    /// Confirm MFA enrollment (platform user).
    pub async fn mfa_confirm_enroll(&self, code: &str) -> Result<Value> {
        let body = serde_json::json!({ "code": code });
        self.post("api/platform/auth/mfa/confirm-enroll", &body)
            .await
    }
}
