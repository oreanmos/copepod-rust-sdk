use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorGroup {
    pub id: String,
    pub app_id: String,
    pub fingerprint: String,
    pub message: String,
    pub first_seen: String,
    pub last_seen: String,
    pub count: i64,
    pub status: String,
    #[serde(default)]
    pub metadata: Option<String>,
    /// Single reports, when one group is read and an app reported it.
    #[serde(default)]
    pub samples: Vec<AppErrorSample>,
}

/// One report of an app error group.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppErrorSample {
    pub id: String,
    pub group_id: String,
    pub app_id: String,
    pub received_at: String,
    pub release: String,
    pub platform: String,
    pub message: String,
    pub stack: String,
    /// JSON text.
    pub context: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alert {
    pub id: String,
    pub app_id: String,
    pub name: String,
    #[serde(default)]
    pub condition: Option<String>,
    #[serde(default)]
    pub channels: Option<String>,
    pub enabled: bool,
    pub created: String,
    pub updated: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertCreate {
    pub name: String,
    #[serde(default)]
    pub condition: Option<String>,
    #[serde(default)]
    pub channels: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertUpdate {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub condition: Option<String>,
    #[serde(default)]
    pub channels: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
}
