use std::{error::Error, fmt};

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Deserializer, Serialize, de::Error as DeError};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, types::Json};
use uuid::Uuid;

use super::sync::SyncStatus;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisMetrics {
    pub metrics_type: String,
    pub value: i32,
    pub raw_value: Option<f64>,
    pub unit: Option<String>,
    pub confidence: f32,
    pub sample_count: i32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisFeedback {
    pub feedback_type: String,
    pub message: String,
    pub corner: Option<i32>,
    pub severity: Option<String>,
    pub confidence: f32,
    pub estimated_time_loss: Option<i32>,
    pub evidence: Option<String>,
    pub supporting_lap_ids: Vec<String>,
    pub track_position_start: Option<f32>,
    pub track_position_end: Option<f32>,
}

/**
 * Database-facing session row structure. JSONB columns remain wrapped in `Json` until
 * the row is converted into the public session representation.
 */
#[derive(Clone, Debug, FromRow)]
pub struct SessionRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub game_id: Uuid,
    pub layout_id: Uuid,
    pub car_id: String,
    pub status: String,
    pub length: i64,
    pub session_type: String,
    pub is_online: bool,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub conditions: String,
    pub average_temperature: f64,
    pub analysis_status: String,
    pub analysis_generated_at: Option<DateTime<Utc>>,
    pub reference_lap_id: Option<Uuid>,
    pub analysis_metrics: Json<Vec<AnalysisMetrics>>,
    pub analysis_feedback: Json<Vec<AnalysisFeedback>>,
    pub metadata_hash: String,
    pub is_public: bool,
}

#[derive(Clone, Debug, FromRow)]
pub struct SessionRowWithUsername {
    #[sqlx(flatten)]
    pub session: SessionRow,

    pub username: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: Uuid,
    pub user_id: Uuid,
    pub game_id: Uuid,
    pub layout_id: Uuid,
    pub car_id: String,
    pub status: String,
    pub length: i64,
    pub session_type: String,
    pub is_online: bool,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub conditions: String,
    pub average_temperature: f64,
    pub analysis_status: String,
    pub analysis_generated_at: Option<DateTime<Utc>>,
    pub reference_lap_id: Option<Uuid>,
    pub analysis_metrics: Vec<AnalysisMetrics>,
    pub analysis_feedback: Vec<AnalysisFeedback>,
    pub metadata_hash: String,
    pub is_public: bool,
}

impl From<SessionRow> for Session {
    /**
     * Converts a `SessionRow` object into a `Session`.
     */
    fn from(row: SessionRow) -> Self {
        Self {
            id: row.id,
            user_id: row.user_id,
            game_id: row.game_id,
            layout_id: row.layout_id,
            car_id: row.car_id,
            status: row.status,
            length: row.length,
            session_type: row.session_type,
            is_online: row.is_online,
            started_at: row.started_at,
            ended_at: row.ended_at,
            conditions: row.conditions,
            average_temperature: row.average_temperature,
            analysis_status: row.analysis_status,
            analysis_generated_at: row.analysis_generated_at,
            reference_lap_id: row.reference_lap_id,
            analysis_metrics: row.analysis_metrics.0,
            analysis_feedback: row.analysis_feedback.0,
            metadata_hash: row.metadata_hash,
            is_public: row.is_public,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionWithUsername {
    #[serde(flatten)]
    pub session: Session,

    pub username: String,
}

impl From<SessionRowWithUsername> for SessionWithUsername {
    /**
     * Converts a `SessionRowWithUsername` object into a `SessionWithUsername`.
     */
    fn from(row: SessionRowWithUsername) -> Self {
        Self {
            session: row.session.into(),
            username: row.username,
        }
    }
}

#[derive(Clone, Debug, FromRow)]
pub struct LapRow {
    pub id: Uuid,
    pub session_id: Uuid,
    pub lap_number: i32,
    pub lap_time: i64,
    pub sector1_time: i64,
    pub sector2_time: i64,
    pub sector3_time: i64,
    pub is_valid: bool,
    pub setup_id: Option<Uuid>,
    pub track_conditions: String,
    pub weather: String,
    pub air_temperature: f64,
    pub track_temperature: f64,
    pub grip_level: String,
    pub rubber_level: f64,
    pub wind_speed: f64,
    pub wind_direction: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LapWithoutSessionId {
    pub id: Uuid,
    pub lap_number: i32,
    pub lap_time: i64,
    pub sector1_time: i64,
    pub sector2_time: i64,
    pub sector3_time: i64,
    pub is_valid: bool,
    pub setup_id: Option<Uuid>,
    pub track_conditions: String,
    pub weather: String,
    pub air_temperature: f64,
    pub track_temperature: f64,
    pub grip_level: String,
    pub rubber_level: f64,
    pub wind_speed: f64,
    pub wind_direction: String,
}

impl From<LapRow> for LapWithoutSessionId {
    /**
     * Converts a `LapRow` object into a `LapWithoutSessionId`.
     */
    fn from(row: LapRow) -> Self {
        Self {
            id: row.id,
            lap_number: row.lap_number,
            lap_time: row.lap_time,
            sector1_time: row.sector1_time,
            sector2_time: row.sector2_time,
            sector3_time: row.sector3_time,
            is_valid: row.is_valid,
            setup_id: row.setup_id,
            track_conditions: row.track_conditions,
            weather: row.weather,
            air_temperature: row.air_temperature,
            track_temperature: row.track_temperature,
            grip_level: row.grip_level,
            rubber_level: row.rubber_level,
            wind_speed: row.wind_speed,
            wind_direction: row.wind_direction,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionWithLaps {
    #[serde(flatten)]
    pub session: SessionWithUsername,

    pub laps: Vec<LapWithoutSessionId>,
}

#[derive(Clone, Debug, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionManifest {
    pub id: Uuid,
    pub game_id: Uuid,
    pub layout_id: Uuid,
    pub car_id: String,
    pub status: String,
    pub session_type: String,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub metadata_hash: String,
    pub is_public: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionUpsertRequest {
    pub id: Uuid,
    pub game_id: Uuid,
    pub layout_id: Uuid,
    pub car_id: String,
    pub status: String,
    pub length: i64,
    pub session_type: String,
    pub is_online: bool,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub conditions: String,
    pub average_temperature: f64,
    pub analysis_status: String,
    pub analysis_generated_at: Option<DateTime<Utc>>,
    pub reference_lap_id: Option<Uuid>,
    pub analysis_metrics: Vec<AnalysisMetrics>,
    pub analysis_feedback: Vec<AnalysisFeedback>,
    #[serde(deserialize_with = "deserialize_metadata_hash")]
    pub metadata_hash: String,
    pub is_public: bool,
    pub laps: Vec<LapUpsertRequest>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LapUpsertRequest {
    pub id: Uuid,
    pub lap_number: i32,
    pub lap_time: i64,
    pub sector1_time: i64,
    pub sector2_time: i64,
    pub sector3_time: i64,
    pub is_valid: bool,
    pub setup_id: Option<Uuid>,
    pub track_conditions: String,
    pub weather: String,
    pub air_temperature: f64,
    pub track_temperature: f64,
    pub grip_level: String,
    pub rubber_level: f64,
    pub wind_speed: f64,
    pub wind_direction: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSyncResult {
    pub id: Uuid,
    pub status: SyncStatus,
    pub metadata_hash: String,
    pub is_public: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSyncResponse {
    pub results: Vec<SessionSyncResult>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionVisibilityRequest {
    pub is_public: bool,
}

#[derive(Clone, Debug, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionVisibilityResponse {
    pub id: Uuid,
    pub is_public: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDeleteResult {
    pub id: Uuid,
    pub status: SyncStatus,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDeleteResponse {
    pub results: Vec<SessionDeleteResult>,
}

/**
 * Error type for metadata hash calculation failures.
 * 
 * # Variants
 * - `InvalidSupportingLapId`: Indicates that a supporting lap ID is not a valid UUID.
 * - `Serialization`: Indicates a failure to serialize the metadata.
 */
#[derive(Debug)]
pub enum MetadataHashError {
    InvalidSupportingLapId(String),
    Serialization(serde_json::Error),
}

impl fmt::Display for MetadataHashError {
    /**
     * Formats the metadata hash error message for display.
     */
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSupportingLapId(id) => {
                write!(formatter, "supporting lap ID is not a valid UUID: {id}")
            }
            Self::Serialization(error) => {
                write!(formatter, "could not serialize metadata: {error}")
            }
        }
    }
}

impl Error for MetadataHashError {
    /**
     * Returns the underlying cause of the metadata hash error, if there is any.
     */
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidSupportingLapId(_) => None,
            Self::Serialization(error) => Some(error),
        }
    }
}

impl From<serde_json::Error> for MetadataHashError {
    /**
     * Converts a `serde_json::Error` into a `MetadataHashError::Serialization`.
     */
    fn from(error: serde_json::Error) -> Self {
        Self::Serialization(error)
    }
}

impl SessionUpsertRequest {
    /**
     * Calculates the canonical desktop metadata hash. The server accepts the submitted hash as
     * authoritative, and this helper documents the cross-client hashing contract and supplies stable
     * fixtures for desktop implementations. This ensures consistent hash calculation across different clients.
     */
    pub fn canonical_metadata_hash(&self) -> Result<String, MetadataHashError> {
        let mut laps = self.laps
            .iter()
            .collect::<Vec<_>>();
        laps.sort_by(|left, right| {
            left.lap_number
                .cmp(&right.lap_number)
                .then_with(|| left.id.as_bytes().cmp(right.id.as_bytes()))
        });

        let canonical_analysis_feedback = self.analysis_feedback
            .iter()
            .map(CanonicalAnalysisFeedback::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        let canonical_laps = laps
            .into_iter()
            .map(CanonicalLapMetadata::from)
            .collect();

        let metadata = CanonicalSessionMetadata {
            id: canonical_uuid(self.id),
            game_id: canonical_uuid(self.game_id),
            layout_id: canonical_uuid(self.layout_id),
            car_id: &self.car_id, // this is a string and not a UUID thus no need to standardize it
            status: &self.status,
            length: self.length,
            session_type: &self.session_type,
            is_online: self.is_online,
            started_at: canonical_timestamp(self.started_at),
            ended_at: canonical_timestamp(self.ended_at),
            conditions: &self.conditions,
            average_temperature: self.average_temperature,
            analysis_status: &self.analysis_status,
            analysis_generated_at: self.analysis_generated_at.map(canonical_timestamp),
            reference_lap_id: self.reference_lap_id.map(canonical_uuid),
            analysis_metrics: &self.analysis_metrics,
            analysis_feedback: canonical_analysis_feedback,
            laps: canonical_laps,
        };

        let canonical_json = serde_json::to_vec(&metadata)?;
        let digest = Sha256::digest(canonical_json);

        Ok(format!("{digest:x}"))
    }
}

/**
 * Standardized representation of session metadata for consistent hashing across clients.
 */
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CanonicalSessionMetadata<'a> {
    id: String,
    game_id: String,
    layout_id: String,
    car_id: &'a str,
    status: &'a str,
    length: i64,
    session_type: &'a str,
    is_online: bool,
    started_at: String,
    ended_at: String,
    conditions: &'a str,
    average_temperature: f64,
    analysis_status: &'a str,
    analysis_generated_at: Option<String>,
    reference_lap_id: Option<String>,
    analysis_metrics: &'a [AnalysisMetrics],
    analysis_feedback: Vec<CanonicalAnalysisFeedback<'a>>,
    laps: Vec<CanonicalLapMetadata<'a>>,
}

/**
 * Standardized representation of analysis feedback for consistent hashing across clients.
 */
#[derive(Serialize)]
struct CanonicalAnalysisFeedback<'a> {
    feedback_type: &'a str,
    message: &'a str,
    corner: Option<i32>,
    severity: Option<&'a str>,
    confidence: f32,
    estimated_time_loss: Option<i32>,
    evidence: Option<&'a str>,
    supporting_lap_ids: Vec<String>,
    track_position_start: Option<f32>,
    track_position_end: Option<f32>,
}

impl<'a> TryFrom<&'a AnalysisFeedback> for CanonicalAnalysisFeedback<'a> {
    type Error = MetadataHashError;

    /**
     * Converts an `AnalysisFeedback` instance into its canonical representation.
     */
    fn try_from(feedback: &'a AnalysisFeedback) -> Result<Self, Self::Error> {
        let supporting_lap_ids = feedback.supporting_lap_ids
            .iter()
            .map(|id| {
                Uuid::parse_str(id)
                    .map(canonical_uuid)
                    .map_err(|_| MetadataHashError::InvalidSupportingLapId(id.clone()))
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self {
            feedback_type: &feedback.feedback_type,
            message: &feedback.message,
            corner: feedback.corner,
            severity: feedback.severity.as_deref(),
            confidence: feedback.confidence,
            estimated_time_loss: feedback.estimated_time_loss,
            evidence: feedback.evidence.as_deref(),
            supporting_lap_ids,
            track_position_start: feedback.track_position_start,
            track_position_end: feedback.track_position_end,
        })
    }
}

/**
 * Standardized representation of lap metadata for consistent hashing across clients.
 */
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CanonicalLapMetadata<'a> {
    id: String,
    lap_number: i32,
    lap_time: i64,
    sector1_time: i64,
    sector2_time: i64,
    sector3_time: i64,
    is_valid: bool,
    setup_id: Option<String>,
    track_conditions: &'a str,
    weather: &'a str,
    air_temperature: f64,
    track_temperature: f64,
    grip_level: &'a str,
    rubber_level: f64,
    wind_speed: f64,
    wind_direction: &'a str,
}

impl<'a> From<&'a LapUpsertRequest> for CanonicalLapMetadata<'a> {
    /**
     * Converts a `LapUpsertRequest` instance into its canonical representation.
     */
    fn from(lap: &'a LapUpsertRequest) -> Self {
        Self {
            id: canonical_uuid(lap.id),
            lap_number: lap.lap_number,
            lap_time: lap.lap_time,
            sector1_time: lap.sector1_time,
            sector2_time: lap.sector2_time,
            sector3_time: lap.sector3_time,
            is_valid: lap.is_valid,
            setup_id: lap.setup_id.map(canonical_uuid),
            track_conditions: &lap.track_conditions,
            weather: &lap.weather,
            air_temperature: lap.air_temperature,
            track_temperature: lap.track_temperature,
            grip_level: &lap.grip_level,
            rubber_level: lap.rubber_level,
            wind_speed: lap.wind_speed,
            wind_direction: &lap.wind_direction,
        }
    }
}

/**
 * Deserializes a metadata hash, ensuring it is a 64-character lowercase hexadecimal SHA-256 string.
 * This ensures that the metadata hash is always in a consistent and valid format for comparison and storage.
 */
fn deserialize_metadata_hash<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let hash = String::deserialize(deserializer)?;
    let is_valid = hash.len() == 64
        && hash.bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));

    if is_valid {
        Ok(hash)
    } else {
        Err(D::Error::custom(
            "Metadata hash must be a 64-character lowercase hexadecimal SHA-256",
        ))
    }
}

/**
 * Converts a `Uuid` into its canonical hyphenated string representation.
 * Returns a 36-character `UUID` with hyphens included.
 */
fn canonical_uuid(uuid: Uuid) -> String {
    uuid.hyphenated().to_string()
}

/**
 * Converts a `DateTime<Utc>` into its canonical RFC 3339 string representation with
 * automatic second formatting and UTC timezone.
 * Returns a string in the format `YYYY-MM-DDTHH:MM:SSZ`.
 */
fn canonical_timestamp(timestamp: DateTime<Utc>) -> String {
    timestamp.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use serde_json::{Value, json};
    use uuid::Uuid;

    use super::{
        AnalysisMetrics, LapWithoutSessionId, Session, SessionSyncResponse, SessionSyncResult,
        SessionUpsertRequest, SessionWithLaps, SessionWithUsername,
    };
    use crate::models::sync::SyncStatus;

    const SESSION_ID: &str = "93b36f5d-1030-4bc8-aefe-daa4a1c6370d";
    const GAME_ID: &str = "333a5bc5-6cd8-409d-bff3-2e6dc696bddf";
    const LAYOUT_ID: &str = "6dc49cc9-df54-4c36-a524-9bbd028fb821";
    const LAP_ID: &str = "54a06a9b-ad3d-49c7-8f5c-8ee16f524e23";

    #[test]
    fn deserializes_complete_request_and_preserves_nullable_fields() {
        let request: SessionUpsertRequest = serde_json::from_value(request_json()).unwrap();

        assert_eq!(request.id, Uuid::parse_str(SESSION_ID).unwrap());
        assert_eq!(request.metadata_hash, "0".repeat(64));
        assert_eq!(request.analysis_generated_at, None);
        assert_eq!(request.reference_lap_id, None);
        assert_eq!(request.laps[0].setup_id, None);
        assert_eq!(
            request.analysis_metrics[0].metrics_type,
            "steering smoothness"
        );
    }

    #[test]
    fn analysis_metrics_round_trip_with_snake_case_fields() {
        let source = r#"[{"metrics_type":"steering smoothness","value":75,"raw_value":6.369,"unit":"corrections/km","confidence":0.7,"sample_count":2},{"metrics_type":"throttle smoothness","value":100,"raw_value":0.0,"unit":"lifts/km","confidence":0.7,"sample_count":2},{"metrics_type":"pace consistency","value":97,"raw_value":0.401,"unit":"%","confidence":0.69,"sample_count":2},{"metrics_type":"braking consistency","value":89,"raw_value":6.22,"unit":"m brake-point deviation","confidence":0.69,"sample_count":2},{"metrics_type":"racing line consistency","value":96,"raw_value":0.367,"unit":"m median spread","confidence":0.62,"sample_count":2}]"#;
        let metrics: Vec<AnalysisMetrics> = serde_json::from_str(source).unwrap();
        let serialized = serde_json::to_string(&metrics).unwrap();
        let round_trip: Vec<AnalysisMetrics> = serde_json::from_str(&serialized).unwrap();

        assert_eq!(round_trip, metrics);
        assert!(serialized.contains("\"metrics_type\""));
        assert!(serialized.contains("\"sample_count\""));
        assert!(!serialized.contains("metricsType"));
    }

    #[test]
    fn rejects_ownership_nested_session_telemetry_and_unknown_fields() {
        for (field, value) in [
            ("userId", json!(Uuid::new_v4())),
            ("telemetry", json!([])),
            ("unexpected", json!(true)),
        ] {
            let mut payload = request_json();
            payload.as_object_mut().unwrap().insert(field.into(), value);

            assert!(serde_json::from_value::<SessionUpsertRequest>(payload).is_err());
        }

        let mut payload = request_json();
        payload["laps"][0]["sessionId"] = json!(SESSION_ID);

        assert!(serde_json::from_value::<SessionUpsertRequest>(payload).is_err());
    }

    #[test]
    fn rejects_malformed_identifiers_timestamps_hashes_and_numbers() {
        for (field, value) in [
            ("id", json!("not-a-uuid")),
            ("startedAt", json!("not-a-timestamp")),
            ("metadataHash", json!("ABC123")),
            ("metadataHash", json!("A".repeat(64))),
        ] {
            let mut payload = request_json();
            payload[field] = value;

            assert!(serde_json::from_value::<SessionUpsertRequest>(payload).is_err());
        }

        assert!(
            serde_json::from_str::<SessionUpsertRequest>("{\"averageTemperature\":NaN}").is_err()
        );
    }

    #[test]
    fn flattened_response_omits_session_id_from_laps() {
        let response = SessionWithLaps {
            session: SessionWithUsername {
                session: session(),
                username: "driver".into(),
            },
            laps: vec![lap()],
        };

        let value = serde_json::to_value(response).unwrap();
        assert_eq!(value["userId"], json!(Uuid::nil()));
        assert_eq!(value["username"], "driver");
        assert_eq!(value["laps"][0]["lapNumber"], 1);
        assert!(value["laps"][0].get("sessionId").is_none());
    }

    #[test]
    fn sync_statuses_and_response_fields_use_wire_names() {
        for (status, expected) in [
            (SyncStatus::Created, "created"),
            (SyncStatus::Updated, "updated"),
            (SyncStatus::Unchanged, "unchanged"),
            (SyncStatus::Deleted, "deleted"),
        ] {
            assert_eq!(serde_json::to_value(status).unwrap(), expected);
        }

        let response = SessionSyncResponse {
            results: vec![SessionSyncResult {
                id: Uuid::nil(),
                status: SyncStatus::Created,
                metadata_hash: "0".repeat(64),
                is_public: true,
            }],
        };

        let value = serde_json::to_value(response).unwrap();
        assert_eq!(value["results"][0]["metadataHash"], "0".repeat(64));
        assert_eq!(value["results"][0]["isPublic"], true);
    }

    #[test]
    fn canonical_hash_is_stable_and_excludes_visibility() {
        let mut request: SessionUpsertRequest = serde_json::from_value(request_json()).unwrap();
        let expected = "1ea7a8f2723b21cbf7d84b0c7f373f3a9cb144acdb76e5cc4ff44bc64c7973cb";

        assert_eq!(request.canonical_metadata_hash().unwrap(), expected);

        // changing the visibility should not affect the canonical metadata hash
        request.is_public = !request.is_public;
        assert_eq!(request.canonical_metadata_hash().unwrap(), expected);
    }

    #[test]
    fn canonical_hash_sorts_laps_by_number_then_id() {
        let mut request: SessionUpsertRequest = serde_json::from_value(request_json()).unwrap();
        let mut second_lap = request.laps[0].clone();
        second_lap.id = Uuid::parse_str("027ed741-a273-4462-b8d6-e60f79d0733f").unwrap();
        second_lap.lap_number = 2;
        request.laps.insert(0, second_lap);

        let expected = request.canonical_metadata_hash().unwrap();
        request.laps.reverse();

        assert_eq!(request.canonical_metadata_hash().unwrap(), expected);
    }

    /**
     * Returns a JSON representation of a `SessionUpsertRequest` with all required fields populated
     * with example data.
     */
    fn request_json() -> Value {
        json!({
            "id": SESSION_ID,
            "gameId": GAME_ID,
            "layoutId": LAYOUT_ID,
            "carId": "bmw_m4_gt3",
            "status": "completed",
            "length": 3600000,
            "sessionType": "practice",
            "isOnline": false,
            "startedAt": "2026-10-12T18:00:00+02:00",
            "endedAt": "2026-10-12T19:00:00+02:00",
            "conditions": "dry",
            "averageTemperature": 24.5,
            "analysisStatus": "generated",
            "analysisGeneratedAt": null,
            "referenceLapId": null,
            "analysisMetrics": [{
                "metrics_type": "steering smoothness",
                "value": 75,
                "raw_value": 6.369,
                "unit": "corrections/km",
                "confidence": 0.7,
                "sample_count": 2
            }],
            "analysisFeedback": [{
                "feedback_type": "braking",
                "message": "Brake earlier",
                "corner": 1,
                "severity": "medium",
                "confidence": 0.8,
                "estimated_time_loss": 120,
                "evidence": "late braking",
                "supporting_lap_ids": [LAP_ID.to_uppercase()],
                "track_position_start": 0.1,
                "track_position_end": 0.2
            }],
            "metadataHash": "0".repeat(64),
            "isPublic": false,
            "laps": [{
                "id": LAP_ID,
                "lapNumber": 1,
                "lapTime": 91234,
                "sector1Time": 30000,
                "sector2Time": 30500,
                "sector3Time": 30734,
                "isValid": true,
                "setupId": null,
                "trackConditions": "dry",
                "weather": "clear",
                "airTemperature": 23.0,
                "trackTemperature": 31.5,
                "gripLevel": "optimum",
                "rubberLevel": 0.8,
                "windSpeed": 2.5,
                "windDirection": "north"
            }]
        })
    }

    /**
     * Returns a `Session` instance with all required fields populated with example data.
     */
    fn session() -> Session {
        Session {
            id: Uuid::parse_str(SESSION_ID).unwrap(),
            user_id: Uuid::nil(),
            game_id: Uuid::parse_str(GAME_ID).unwrap(),
            layout_id: Uuid::parse_str(LAYOUT_ID).unwrap(),
            car_id: "bmw_m4_gt3".into(),
            status: "completed".into(),
            length: 3600000,
            session_type: "practice".into(),
            is_online: false,
            started_at: Utc.with_ymd_and_hms(2026, 10, 12, 16, 0, 0).unwrap(),
            ended_at: Utc.with_ymd_and_hms(2026, 10, 12, 17, 0, 0).unwrap(),
            conditions: "dry".into(),
            average_temperature: 24.5,
            analysis_status: "generated".into(),
            analysis_generated_at: None,
            reference_lap_id: None,
            analysis_metrics: Vec::new(),
            analysis_feedback: Vec::new(),
            metadata_hash: "0".repeat(64),
            is_public: false,
        }
    }

    /**
     * Returns a `LapWithoutSessionId` instance with all required fields populated with example data.
     */
    fn lap() -> LapWithoutSessionId {
        LapWithoutSessionId {
            id: Uuid::parse_str(LAP_ID).unwrap(),
            lap_number: 1,
            lap_time: 91234,
            sector1_time: 30000,
            sector2_time: 30500,
            sector3_time: 30734,
            is_valid: true,
            setup_id: None,
            track_conditions: "dry".into(),
            weather: "clear".into(),
            air_temperature: 23.0,
            track_temperature: 31.5,
            grip_level: "optimum".into(),
            rubber_level: 0.8,
            wind_speed: 2.5,
            wind_direction: "north".into(),
        }
    }
}
