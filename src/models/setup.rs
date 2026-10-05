use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::prelude::FromRow;
use uuid::Uuid;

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
    pub setup: Setup,
    pub values: Vec<SetupValueWithoutId>,
}
