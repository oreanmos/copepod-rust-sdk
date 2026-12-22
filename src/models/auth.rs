use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Successful authentication response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResponse {
    pub token: String,
    pub refresh_token: String,
    /// The signed-in person. A platform sign-in sends this as `user`, an app sign-in as
    /// `record`; both are read here.
    #[serde(alias = "record")]
    pub user: User,
}

/// MFA challenge returned when MFA is required. `Debug` leaves the token out.
#[derive(Clone, Serialize, Deserialize)]
pub struct MfaChallenge {
    pub mfa_required: bool,
    /// Finishes the sign-in together with a code. Short-lived.
    pub mfa_token: String,
}

impl std::fmt::Debug for MfaChallenge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MfaChallenge")
            .field("mfa_required", &self.mfa_required)
            .field("mfa_token", &"<redacted>")
            .finish()
    }
}

/// Response from MFA enrollment endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaEnrollResponse {
    pub qr_svg: String,
    pub totp_uri: String,
    pub recovery_codes: Vec<String>,
}

/// Result of an app login attempt — either success or MFA challenge.
#[derive(Debug, Clone)]
pub enum AppLoginResult {
    /// Login succeeded, tokens issued.
    Success(AuthResponse),
    /// MFA is required, caller must verify with the mfa_token.
    MfaRequired(MfaChallenge),
}

/// Request body of `PATCH .../auth/{collection}/me`: today the only writable
/// field of an app user's own auth record is `locale`, the language of their
/// auth mails (stored normalised on the record). Omitted from the JSON when
/// `None`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateMeRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

/// A platform or app user.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub email: String,
    #[serde(default)]
    pub name: Option<String>,
    /// A platform user sends a bool, an app record sends 0 or 1.
    #[serde(default, deserialize_with = "bool_or_flag")]
    pub verified: bool,
    /// An app record's own `avatar` field. A platform user has [`User::avatar_url`].
    #[serde(default)]
    pub avatar: Option<String>,
    /// The picture of a platform user.
    #[serde(default)]
    pub avatar_url: Option<String>,
    /// The Unix epoch when absent: a platform sign-in answer sends only `id`, `email` and
    /// `name`; read `get_me` for the dates.
    #[serde(default)]
    pub created: DateTime<Utc>,
    /// As [`User::created`].
    #[serde(default)]
    pub updated: DateTime<Utc>,
}

fn bool_or_flag<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::Bool(flag) => Ok(flag),
        serde_json::Value::Number(n) => Ok(n.as_i64().is_some_and(|n| n != 0)),
        serde_json::Value::Null => Ok(false),
        other => Err(serde::de::Error::custom(format!(
            "expected a bool or 0/1, got {other}"
        ))),
    }
}
