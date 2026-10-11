use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncStatus {
    Created,
    Updated,
    Unchanged,
    Deleted,
}

#[derive(Clone, Debug, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub id: Uuid,
    pub name: String,
    pub user_id: Uuid,
    pub game_id: Uuid,
    pub track_id: Uuid,
    pub car_id: Option<String>,
    pub conditions: String,
    pub source_path: Option<String>,
    pub values_hash: String,
    pub created_at: DateTime<Utc>,
    pub last_updated_at: DateTime<Utc>,
    pub is_public: bool,
}

#[derive(Clone, Debug, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupWithUsername {
    #[sqlx(flatten)]
    #[serde(flatten)]
    pub setup: Setup,

    pub username: String,
}

#[derive(Clone, Debug, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupValue {
    pub setup_id: Uuid,
    pub category: String,
    pub key: String,
    pub value: f64,
    pub additional_value: Option<String>,
    pub unit: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupValueWithoutId {
    pub category: String,
    pub key: String,
    pub value: f64,
    pub additional_value: Option<String>,
    pub unit: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupWithValues {
    #[serde(flatten)]
    pub setup: SetupWithUsername,

    pub values: Vec<SetupValueWithoutId>,
}

#[derive(Clone, Debug, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupManifest {
    pub id: Uuid,
    pub name: String,
    pub game_id: Uuid,
    pub track_id: Uuid,
    pub car_id: Option<String>,
    pub conditions: String,
    pub values_hash: String,
    pub last_updated_at: DateTime<Utc>,
    pub is_public: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupUpsertRequest {
    pub id: Uuid,
    pub name: String,
    pub game_id: Uuid,
    pub track_id: Uuid,
    pub car_id: Option<String>,
    pub conditions: String,
    pub values_hash: String,
    pub created_at: DateTime<Utc>,
    pub last_updated_at: DateTime<Utc>,
    pub is_public: bool,
    pub values: Vec<SetupValueRequest>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupValueRequest {
    pub category: String,
    pub key: String,
    pub value: f64,
    pub additional_value: Option<String>,
    pub unit: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupSyncResult {
    pub id: Uuid,
    pub status: SyncStatus,
    pub values_hash: String,
    pub last_updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SetupSyncResponse {
    pub results: Vec<SetupSyncResult>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupVisibilityRequest {
    pub is_public: bool,
}

#[derive(Clone, Debug, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupVisibilityResponse {
    pub id: Uuid,
    pub is_public: bool,
    pub last_updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupFavoriteResponse {
    pub id: Uuid,
    pub is_favorite: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SetupDeleteResult {
    pub id: Uuid,
    pub status: SyncStatus,
}

#[derive(Clone, Debug, Serialize)]
pub struct SetupDeleteResponse {
    pub results: Vec<SetupDeleteResult>,
}
