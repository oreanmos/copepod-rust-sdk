use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// An application role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppRole {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub app_id: String,
    pub created: DateTime<Utc>,
    pub updated: DateTime<Utc>,
}

/// A user-role assignment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRole {
    pub user_id: String,
    pub role_id: String,
    #[serde(default)]
    pub role_name: Option<String>,
    pub created: DateTime<Utc>,
}

/// The answer of giving a user a role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleAssigned {
    pub assigned: bool,
}

/// An action entry (permission).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionEntry {
    /// `action_key` on the wire.
    #[serde(alias = "action_key")]
    pub key: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// `handler_group` on the wire.
    #[serde(default, alias = "handler_group")]
    pub group: Option<String>,
}

/// Mapping of an action to a role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionRoleMapping {
    pub action_key: String,
    pub role_id: String,
    pub allowed: bool,
}
