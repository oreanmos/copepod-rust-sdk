use serde::{Deserialize, Serialize};

/// An entry in the audit log.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: String,
    /// Who did it. `actor_id` on the wire.
    #[serde(default, alias = "actor_id")]
    pub user_id: Option<String>,
    #[serde(default)]
    pub actor_type: Option<String>,
    pub action: String,
    pub resource_type: Option<String>,
    pub resource_id: Option<String>,
    pub metadata: Option<serde_json::Value>,
    /// `ip` on the wire.
    #[serde(default, alias = "ip")]
    pub ip_address: Option<String>,
    /// `created` on the wire.
    #[serde(alias = "created")]
    pub created_at: String,
}
