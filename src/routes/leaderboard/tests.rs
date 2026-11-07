use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use crate::{
    auth::AuthService,
    services::{
        common_data::CommonDataService, leaderboard::LeaderboardService, session::SessionService,
        setup::SetupService,
    },
    state::AppState,
    structs::AuthCookieSameSite,
};

use super::router;

const GAME_ID: &str = "333a5bc5-6cd8-409d-bff3-2e6dc696bddf";
const LAYOUT_ID: &str = "6dc49cc9-df54-4c36-a524-9bbd028fb821";
const BMW_ID: &str = "bmw_m4_gt3";
const AUDI_ID: &str = "audi_r8_lms_evo";
const KTM_ID: &str = "ktm_xbow";

#[sqlx::test]
async fn leaderboard_applies_eligibility_personal_bests_ranking_and_visibility(
    pool: PgPool,
) -> sqlx::Result<()> {
    let first_user = create_user(&pool, "driver-one").await?;
    let second_user = create_user(&pool, "driver-two").await?;
    let third_user = create_user(&pool, "driver-three").await?;
    let private_user = create_user(&pool, "private-driver").await?;

    let first_session = test_uuid(100);
    insert_session(
        &pool,
        first_session,
        first_user,
        BMW_ID,
        "dry",
        true,
        "2026-10-20T12:00:00Z",
    )
        .await?;
    insert_lap(&pool, first_session, test_uuid(101), 90_000, true).await?;
    insert_lap(&pool, first_session, test_uuid(102), 50_000, false).await?;
    insert_lap(&pool, first_session, test_uuid(103), 0, true).await?;
    insert_lap(&pool, first_session, test_uuid(104), -1, true).await?;

    let first_faster_session = test_uuid(110);
    insert_session(
        &pool,
        first_faster_session,
        first_user,
        AUDI_ID,
        "dry",
        true,
        "2026-10-20T14:00:00Z",
    )
        .await?;
    insert_lap(&pool, first_faster_session, test_uuid(111), 89_000, true).await?;

    let second_session = test_uuid(120);
    insert_session(
        &pool,
        second_session,
        second_user,
        BMW_ID,
        "dry",
        true,
        "2026-10-20T13:00:00Z",
    )
        .await?;
    insert_lap(&pool, second_session, test_uuid(121), 89_000, true).await?;

    let third_session = test_uuid(130);
    insert_session(
        &pool,
        third_session,
        third_user,
        BMW_ID,
        "dry",
        true,
        "2026-10-20T11:00:00Z",
    )
        .await?;
    insert_lap(&pool, third_session, test_uuid(131), 91_000, true).await?;

    let private_session = test_uuid(140);
    insert_session(
        &pool,
        private_session,
        private_user,
        BMW_ID,
        "dry",
        false,
        "2026-10-20T10:00:00Z",
    )
        .await?;
    insert_lap(&pool, private_session, test_uuid(141), 70_000, true).await?;

    let wet_session = test_uuid(150);
    insert_session(
        &pool,
        wet_session,
        first_user,
        BMW_ID,
        "wet",
        true,
        "2026-10-20T15:00:00Z",
    )
        .await?;
    insert_lap(&pool, wet_session, test_uuid(151), 95_000, true).await?;

    let invalid_only_session = test_uuid(160);
    insert_session(
        &pool,
        invalid_only_session,
        first_user,
        BMW_ID,
        "damp",
        true,
        "2026-10-20T16:00:00Z",
    )
        .await?;
    insert_lap(&pool, invalid_only_session, test_uuid(161), 80_000, false).await?;

    let gt2_session = test_uuid(170);
    insert_session(
        &pool,
        gt2_session,
        first_user,
        KTM_ID,
        "dry",
        true,
        "2026-10-20T17:00:00Z",
    )
        .await?;
    insert_lap(&pool, gt2_session, test_uuid(171), 85_000, true).await?;

    let app = test_app(pool.clone());
    let options = get_json(&app, "/leaderboards/options").await;
    let categories = options["categories"].as_array().unwrap();

    assert_eq!(categories.len(), 3);
    assert!(categories.iter().all(|category| {
        category["gameId"] == GAME_ID
            && category["layoutId"] == LAYOUT_ID
            && category["gameName"] == "Assetto Corsa Competizione"
            && category["trackName"] == "Circuit de Barcelona-Catalunya"
            && category["layoutName"] == "GP"
    }));
    assert!(
        categories
            .iter()
            .any(|category| { category["carClass"] == "GT3" && category["conditions"] == "dry" })
    );
    assert!(
        categories
            .iter()
            .any(|category| { category["carClass"] == "GT3" && category["conditions"] == "wet" })
    );
    assert!(
        categories
            .iter()
            .any(|category| { category["carClass"] == "GT2" && category["conditions"] == "dry" })
    );

    let first_page = get_json(&app, &leaderboard_uri("GT3", "dry", 1, 1)).await;
    assert_eq!(first_page["total"], 3);
    assert_eq!(first_page["entries"].as_array().unwrap().len(), 1);
    assert_eq!(first_page["entries"][0]["rank"], 2);
    assert_eq!(first_page["entries"][0]["username"], "driver-one");
    assert_eq!(first_page["entries"][0]["carName"], "Audi R8 LMS Evo");
    assert_eq!(first_page["entries"][0]["lapTime"], 89_000);
    assert_eq!(
        first_page["entries"][0]["sessionId"],
        first_faster_session.to_string()
    );
    assert_eq!(
        first_page["entries"][0]["sessionEndedAt"],
        "2026-10-20T14:00:00Z"
    );

    let full_board = get_json(&app, &leaderboard_uri("GT3", "dry", 0, 50)).await;
    let repeated_board = get_json(&app, &leaderboard_uri("GT3", "dry", 0, 50)).await;
    assert_eq!(full_board, repeated_board);
    assert_eq!(full_board["entries"][0]["username"], "driver-two");
    assert_eq!(full_board["entries"][0]["rank"], 1);
    assert_eq!(full_board["entries"][1]["rank"], 2);
    assert_eq!(full_board["entries"][2]["rank"], 3);

    let wet_board = get_json(&app, &leaderboard_uri("GT3", "wet", 0, 50)).await;
    assert_eq!(wet_board["total"], 1);
    assert_eq!(
        wet_board["entries"][0]["sessionId"],
        wet_session.to_string()
    );
    assert_eq!(wet_board["entries"][0]["lapTime"], 95_000);

    let gt2_board = get_json(&app, &leaderboard_uri("GT2", "dry", 0, 50)).await;
    assert_eq!(gt2_board["total"], 1);
    assert_eq!(
        gt2_board["entries"][0]["sessionId"],
        gt2_session.to_string()
    );
    assert_eq!(gt2_board["entries"][0]["carName"], "KTM Xbow");

    sqlx::query("UPDATE sessions SET is_public = FALSE WHERE id = $1")
        .bind(second_session)
        .execute(&pool)
        .await?;
    let after_visibility_change = get_json(&app, &leaderboard_uri("GT3", "dry", 0, 50)).await;
    assert_eq!(after_visibility_change["total"], 2);
    assert_eq!(
        after_visibility_change["entries"][0]["username"],
        "driver-one"
    );
    assert_eq!(after_visibility_change["entries"][0]["rank"], 1);

    sqlx::query("UPDATE sessions SET is_public = FALSE WHERE id = $1")
        .bind(wet_session)
        .execute(&pool)
        .await?;
    let options = get_json(&app, "/leaderboards/options").await;
    let categories = options["categories"].as_array().unwrap();
    assert_eq!(categories.len(), 2);
    assert!(
        categories
            .iter()
            .all(|category| category["conditions"] == "dry")
    );

    Ok(())
}

#[sqlx::test]
async fn leaderboard_returns_empty_results_for_unknown_categories_and_pages(
    pool: PgPool,
) -> sqlx::Result<()> {
    let user_id = create_user(&pool, "known-driver").await?;
    let session_id = test_uuid(200);
    insert_session(
        &pool,
        session_id,
        user_id,
        BMW_ID,
        "dry",
        true,
        "2026-10-20T12:00:00Z",
    )
        .await?;
    insert_lap(&pool, session_id, test_uuid(201), 90_000, true).await?;

    let app = test_app(pool);
    let unknown = get_json(
        &app,
        "/leaderboards?gameId=unknown&layoutId=unknown&carClass=GT3&conditions=dry&offset=0&limit=50",
    )
        .await;
    assert_eq!(unknown["total"], 0);
    assert_eq!(unknown["entries"], serde_json::json!([]));

    let beyond_last_page = get_json(&app, &leaderboard_uri("GT3", "dry", 10, 50)).await;
    assert_eq!(beyond_last_page["total"], 1);
    assert_eq!(beyond_last_page["entries"], serde_json::json!([]));

    Ok(())
}

#[sqlx::test]
async fn leaderboard_rejects_every_missing_or_invalid_query_parameter(
    pool: PgPool,
) -> sqlx::Result<()> {
    let app = test_app(pool);
    let invalid_queries = [
        (
            "layoutId=x&carClass=GT3&conditions=dry&offset=0&limit=50",
            "gameId",
        ),
        (
            "gameId=x&carClass=GT3&conditions=dry&offset=0&limit=50",
            "layoutId",
        ),
        (
            "gameId=x&layoutId=x&conditions=dry&offset=0&limit=50",
            "carClass",
        ),
        (
            "gameId=x&layoutId=x&carClass=GT3&offset=0&limit=50",
            "conditions",
        ),
        (
            "gameId=x&layoutId=x&carClass=GT3&conditions=dry&limit=50",
            "offset",
        ),
        (
            "gameId=x&layoutId=x&carClass=GT3&conditions=dry&offset=0",
            "limit",
        ),
        (
            "gameId=&layoutId=x&carClass=GT3&conditions=dry&offset=0&limit=50",
            "gameId",
        ),
        (
            "gameId=x&layoutId=&carClass=GT3&conditions=dry&offset=0&limit=50",
            "layoutId",
        ),
        (
            "gameId=x&layoutId=x&carClass=&conditions=dry&offset=0&limit=50",
            "carClass",
        ),
        (
            "gameId=x&layoutId=x&carClass=GT3&conditions=&offset=0&limit=50",
            "conditions",
        ),
        (
            "gameId=x&layoutId=x&carClass=GT3&conditions=dry&offset=-1&limit=50",
            "offset",
        ),
        (
            "gameId=x&layoutId=x&carClass=GT3&conditions=dry&offset=nope&limit=50",
            "offset",
        ),
        (
            "gameId=x&layoutId=x&carClass=GT3&conditions=dry&offset=0&limit=0",
            "limit",
        ),
        (
            "gameId=x&layoutId=x&carClass=GT3&conditions=dry&offset=0&limit=101",
            "limit",
        ),
        (
            "gameId=x&layoutId=x&carClass=GT3&conditions=dry&offset=0&limit=nope",
            "limit",
        ),
    ];

    for (query, expected_field) in invalid_queries {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/leaderboards?{query}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "query: {query}");

        let body = response_json(response).await;
        assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
        assert_eq!(body["error"]["field"], expected_field);
    }

    Ok(())
}

#[sqlx::test]
async fn leaderboard_maps_query_extraction_and_database_failures(
    pool: PgPool,
) -> sqlx::Result<()> {
    let app = test_app(pool.clone());

    let malformed_query_response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/leaderboards?gameId=first&gameId=second")
                .body(Body::empty())
                .expect("test request should be valid"),
        )
        .await
        .expect("malformed query request should complete");
    assert_eq!(malformed_query_response.status(), StatusCode::BAD_REQUEST);
    let malformed_body = response_json(malformed_query_response).await;
    assert_eq!(malformed_body["error"]["code"], "VALIDATION_ERROR");
    assert_eq!(malformed_body["error"]["field"], "query");

    pool.close().await;

    let database_error_response = app
        .oneshot(
            Request::builder()
                .uri("/leaderboards/options")
                .body(Body::empty())
                .expect("test request should be valid"),
        )
        .await
        .expect("database-error request should complete");
    assert_eq!(
        database_error_response.status(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert_eq!(
        response_json(database_error_response).await["error"]["code"],
        "INTERNAL_ERROR"
    );

    Ok(())
}

/**
 * Creates a test application instance with the given database pool.
 */
fn test_app(pool: PgPool) -> Router {
    let state = AppState {
        db: pool.clone(),
        auth: AuthService::new(pool.clone(), "unused-test-password-hash".to_string()),
        common_data: CommonDataService::new(pool.clone()),
        leaderboard: LeaderboardService::new(pool.clone()),
        session: SessionService::new(pool.clone()),
        setup: SetupService::new(pool),
        frontend_origins: Vec::new(),
        auth_cookie_secure: false,
        auth_cookie_same_site: AuthCookieSameSite::Lax,
    };

    router().with_state(state)
}

/**
 * Creates a new user in the database with the given username. Returns the generated user ID.
 */
async fn create_user(pool: &PgPool, username: &str) -> sqlx::Result<Uuid> {
    let user_id = Uuid::new_v4();
    sqlx::query(
        r#"
        INSERT INTO users (id, username, email, password_hash)
        VALUES ($1, $2, $3, 'unused-test-password-hash')
        "#,
    )
        .bind(user_id)
        .bind(username)
        .bind(format!("{username}@example.test"))
        .execute(pool)
        .await?;

    Ok(user_id)
}

/**
 * Inserts a new session into the database with the given parameters.
 */
async fn insert_session(
    pool: &PgPool,
    id: Uuid,
    user_id: Uuid,
    car_id: &str,
    conditions: &str,
    is_public: bool,
    ended_at: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        r#"
        INSERT INTO sessions (
            id, user_id, game_id, layout_id, car_id, status, length, session_type,
            is_online, started_at, ended_at, conditions, average_temperature,
            analysis_status, analysis_generated_at, reference_lap_id, analysis_metrics,
            analysis_feedback, metadata_hash, is_public
        )
        VALUES (
            $1, $2, $3, $4, $5, 'completed', 3600000, 'practice', FALSE,
            $6 - INTERVAL '1 hour', $6, $7, 24.0, 'generated', NULL, NULL,
            '[]'::jsonb, '[]'::jsonb, $8, $9
        )
        "#,
    )
        .bind(id)
        .bind(user_id)
        .bind(Uuid::parse_str(GAME_ID).unwrap())
        .bind(Uuid::parse_str(LAYOUT_ID).unwrap())
        .bind(car_id)
        .bind(timestamp(ended_at))
        .bind(conditions)
        .bind("a".repeat(64))
        .bind(is_public)
        .execute(pool)
        .await?;

    Ok(())
}

/**
 * Inserts a new lap into the database with the given parameters.
 */
async fn insert_lap(
    pool: &PgPool,
    session_id: Uuid,
    id: Uuid,
    lap_time: i64,
    is_valid: bool,
) -> sqlx::Result<()> {
    sqlx::query(
        r#"
        INSERT INTO laps (
            id, session_id, lap_number, lap_time, sector1_time, sector2_time,
            sector3_time, is_valid, setup_id, track_conditions, weather,
            air_temperature, track_temperature, grip_level, rubber_level,
            wind_speed, wind_direction
        )
        VALUES (
            $1, $2, 1, $3, 30000, 30000, 30000, $4, NULL, 'dry', 'clear',
            23.0, 31.0, 'optimum', 0.8, 2.0, 'north'
        )
        "#,
    )
        .bind(id)
        .bind(session_id)
        .bind(lap_time)
        .bind(is_valid)
        .execute(pool)
        .await?;

    Ok(())
}

/**
 * Constructs the URI for the leaderboard endpoint with the given parameters.
 */
fn leaderboard_uri(car_class: &str, conditions: &str, offset: i64, limit: i64) -> String {
    format!(
        "/leaderboards?gameId={GAME_ID}&layoutId={LAYOUT_ID}&carClass={car_class}&conditions={conditions}&offset={offset}&limit={limit}"
    )
}

/**
 * Sends a GET request to the given URI on the test application and returns the JSON response.
 */
async fn get_json(app: &Router, uri: &str) -> Value {
    let response = app
        .clone()
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK, "uri: {uri}");
    response_json(response).await
}

/**
 * Extracts the JSON body from the given response.
 */
async fn response_json(response: axum::response::Response) -> Value {
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    serde_json::from_slice(&body).unwrap()
}

/**
 * Converts the given RFC 3339 timestamp string to a `DateTime<Utc>`.
 */
fn timestamp(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .unwrap()
        .with_timezone(&Utc)
}

/**
 * Converts the given value to a `Uuid`.
 */
fn test_uuid(value: u128) -> Uuid {
    Uuid::from_u128(value)
}
