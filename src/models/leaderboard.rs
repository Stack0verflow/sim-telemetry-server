use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, FromRow, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardCategoryOption {
    pub game_id: Uuid,
    pub game_name: String,
    pub layout_id: Uuid,
    pub track_name: String,
    pub layout_name: String,
    pub car_class: String,
    pub conditions: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardOptionsResponse {
    pub categories: Vec<LeaderboardCategoryOption>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardRequest {
    pub game_id: Option<String>,
    pub layout_id: Option<String>,
    pub car_class: Option<String>,
    pub conditions: Option<String>,
    pub offset: Option<String>,
    pub limit: Option<String>,
}

#[derive(Debug)]
pub struct LeaderboardFilter {
    pub game_id: Uuid,
    pub layout_id: Uuid,
    pub car_class: String,
    pub conditions: String,
    pub offset: i64,
    pub limit: i64,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardEntry {
    pub rank: i64,
    pub username: String,
    pub car_name: String,
    pub lap_time: i64,
    pub session_id: Uuid,
    pub session_ended_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardResponse {
    pub entries: Vec<LeaderboardEntry>,
    pub total: i64,
}

#[derive(Debug, FromRow)]
pub struct LeaderboardPageRow {
    pub rank: Option<i64>,
    pub username: Option<String>,
    pub car_name: Option<String>,
    pub lap_time: Option<i64>,
    pub session_id: Option<Uuid>,
    pub session_ended_at: Option<DateTime<Utc>>,
    pub total: i64,
}

impl LeaderboardPageRow {
    /** Converts a `LeaderboardPageRow` into a `LeaderboardEntry` if all required fields are present */
    pub fn into_entry(self) -> Option<LeaderboardEntry> {
        Some(LeaderboardEntry {
            rank: self.rank?,
            username: self.username?,
            car_name: self.car_name?,
            lap_time: self.lap_time?,
            session_id: self.session_id?,
            session_ended_at: self.session_ended_at?,
        })
    }
}
