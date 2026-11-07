use std::collections::HashMap;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
    response::Response,
};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use crate::{
    auth::AuthService,
    models::{
        session::{AnalysisFeedback, SessionUpsertRequest},
        sync::SyncStatus,
    },
    repositories::session::{self as session_repository, SaveSessionError},
    security,
    services::{
        common_data::CommonDataService, leaderboard::LeaderboardService, session::SessionService,
        setup::SetupService,
    },
    state::AppState,
    structs::AuthCookieSameSite,
};

use super::router;

const FRONTEND_ORIGIN: &str = "http://frontend.test";
const COOKIE_NAME: &str = "sim_session";
const GAME_ID: &str = "333a5bc5-6cd8-409d-bff3-2e6dc696bddf";
const OTHER_GAME_ID: &str = "265127dd-2753-4437-b175-bffd6e18f132";
const TRACK_ID: &str = "ae1a0c44-2df2-4335-8cba-541fa1873ddc";
const TRACK_LAYOUT_ID: &str = "6dc49cc9-df54-4c36-a524-9bbd028fb821";
const OTHER_TRACK_LAYOUT_ID: &str = "3709dbbb-b78e-4c9c-9b7a-c1346141cd09";
const CAR_ID: &str = "bmw_m4_gt3";
const OTHER_CAR_ID: &str = "ktm_xbow";

#[sqlx::test]
async fn schema_has_expected_types_and_no_telemetry_columns(pool: PgPool) -> sqlx::Result<()> {
    let columns = sqlx::query_as::<_, (String, String, String, String)>(
        r#"
        SELECT table_name, column_name, data_type, udt_name
        FROM information_schema.columns
        WHERE table_schema = current_schema()
          AND table_name IN ('sessions', 'laps')
        "#,
    )
        .fetch_all(&pool)
        .await?;

    let columns: HashMap<(String, String), (String, String)> = columns
        .into_iter()
        .map(|(table, column, data_type, udt_name)| ((table, column), (data_type, udt_name)))
        .collect();

    assert_column(&columns, "sessions", "id", "uuid", "uuid");
    assert_column(
        &columns,
        "sessions",
        "started_at",
        "timestamp with time zone",
        "timestamptz",
    );
    assert_column(&columns, "sessions", "analysis_metrics", "jsonb", "jsonb");
    assert_column(&columns, "sessions", "length", "bigint", "int8");
    assert_column(
        &columns,
        "sessions",
        "average_temperature",
        "double precision",
        "float8",
    );
    assert_column(&columns, "sessions", "is_online", "boolean", "bool");
    assert_column(&columns, "laps", "id", "uuid", "uuid");
    assert_column(&columns, "laps", "lap_time", "bigint", "int8");
    assert_column(
        &columns,
        "laps",
        "track_temperature",
        "double precision",
        "float8",
    );

    assert!(
        columns.keys()
            .all(|(_, column)| !column.to_ascii_lowercase().contains("telemetry"))
    );

    Ok(())
}

#[sqlx::test]
async fn schema_foreign_key_actions_cascade_and_null_links(pool: PgPool) -> sqlx::Result<()> {
    let user_id = create_user(&pool, "schema-owner").await?;
    let setup_id = test_uuid(1);
    let session_id = test_uuid(2);
    let reference_lap_id = test_uuid(3);
    let remaining_lap_id = test_uuid(4);
    create_setup(&pool, setup_id, user_id, false).await?;

    let mut payload = session_payload(
        session_id,
        &[reference_lap_id, remaining_lap_id],
        &metadata_hash('a'),
        false,
    );
    payload["referenceLapId"] = json!(reference_lap_id);
    payload["laps"][0]["setupId"] = json!(setup_id);

    session_repository::upsert_session_with_laps(&pool, typed_request(&payload), user_id)
        .await
        .expect("schema fixture should be inserted");

    sqlx::query("DELETE FROM setups WHERE id = $1")
        .bind(setup_id)
        .execute(&pool)
        .await?;

    let stored_setup_id: Option<Uuid> =
        sqlx::query_scalar("SELECT setup_id FROM laps WHERE id = $1")
            .bind(reference_lap_id)
            .fetch_one(&pool)
            .await?;
    assert_eq!(stored_setup_id, None);

    sqlx::query("DELETE FROM laps WHERE id = $1")
        .bind(reference_lap_id)
        .execute(&pool)
        .await?;

    let stored_reference_lap_id: Option<Uuid> =
        sqlx::query_scalar("SELECT reference_lap_id FROM sessions WHERE id = $1")
            .bind(session_id)
            .fetch_one(&pool)
            .await?;
    assert_eq!(stored_reference_lap_id, None);

    sqlx::query("DELETE FROM sessions WHERE id = $1")
        .bind(session_id)
        .execute(&pool)
        .await?;
    assert_eq!(lap_count(&pool, remaining_lap_id).await?, 0);

    Ok(())
}

#[sqlx::test]
async fn schema_reference_lap_must_belong_to_its_session(pool: PgPool) -> sqlx::Result<()> {
    let user_id = create_user(&pool, "reference-owner").await?;
    let first_session_id = test_uuid(10);
    let second_session_id = test_uuid(11);
    let first_lap_id = test_uuid(12);
    let second_lap_id = test_uuid(13);

    session_repository::sync_sessions(
        &pool,
        vec![
            typed_request(&session_payload(
                first_session_id,
                &[first_lap_id],
                &metadata_hash('a'),
                false,
            )),
            typed_request(&session_payload(
                second_session_id,
                &[second_lap_id],
                &metadata_hash('b'),
                false,
            )),
        ],
        user_id,
    )
        .await
        .expect("reference fixtures should be inserted");

    let mut valid_transaction = pool.begin()
        .await?;
    sqlx::query("UPDATE sessions SET reference_lap_id = $2 WHERE id = $1")
        .bind(first_session_id)
        .bind(first_lap_id)
        .execute(&mut *valid_transaction)
        .await?;
    valid_transaction.commit()
        .await?;

    let mut invalid_transaction = pool.begin()
        .await?;
    sqlx::query("UPDATE sessions SET reference_lap_id = $2 WHERE id = $1")
        .bind(first_session_id)
        .bind(second_lap_id)
        .execute(&mut *invalid_transaction)
        .await?;
    assert!(
        invalid_transaction.commit()
            .await
            .is_err()
    );

    let stored_reference: Option<Uuid> =
        sqlx::query_scalar("SELECT reference_lap_id FROM sessions WHERE id = $1")
            .bind(first_session_id)
            .fetch_one(&pool)
            .await?;
    assert_eq!(stored_reference, Some(first_lap_id));

    Ok(())
}

#[sqlx::test]
async fn repository_sync_lifecycle_is_authoritative_and_ordered(pool: PgPool) -> sqlx::Result<()> {
    let user_id = create_user(&pool, "repository-owner").await?;
    let older_session_id = test_uuid(20);
    let newer_session_id = test_uuid(21);
    let high_lap_id = test_uuid(29);
    let low_lap_id = test_uuid(22);

    let mut older_request = typed_request(&session_payload(
        older_session_id,
        &[high_lap_id, low_lap_id],
        &metadata_hash('a'),
        false,
    ));
    older_request.started_at = timestamp("2026-10-10T10:00:00Z");
    older_request.ended_at = timestamp("2026-10-10T11:00:00Z");
    older_request.laps[0].lap_number = 1;
    older_request.laps[1].lap_number = 1;

    let mut newer_request = typed_request(&session_payload(
        newer_session_id,
        &[test_uuid(23)],
        &metadata_hash('b'),
        false,
    ));
    newer_request.started_at = timestamp("2026-10-11T10:00:00Z");
    newer_request.ended_at = timestamp("2026-10-11T11:00:00Z");

    let created =
        session_repository::sync_sessions(&pool, vec![older_request.clone(), newer_request.clone()], user_id)
            .await
            .expect("initial sync should succeed");
    assert_eq!(created.len(), 2);
    assert_eq!(created[0].id, older_session_id);
    assert_eq!(created[1].id, newer_session_id);
    assert!(
        created
            .iter()
            .all(|result| result.status == SyncStatus::Created)
    );

    let sessions = session_repository::get_all_sessions_by_user(&pool, user_id)
        .await?
        .expect("user should exist");
    assert_eq!(sessions[0].session.session.id, newer_session_id);
    assert_eq!(sessions[1].session.session.id, older_session_id);
    assert_eq!(sessions[1].laps[0].id, low_lap_id);
    assert_eq!(sessions[1].laps[1].id, high_lap_id);

    let unchanged = session_repository::sync_sessions(&pool, vec![older_request.clone()], user_id)
        .await
        .expect("identical retry should succeed");
    assert_eq!(unchanged[0].status, SyncStatus::Unchanged);
    assert_eq!(session_count(&pool, newer_session_id).await?, 1);

    let mut untrusted_change = older_request.clone();
    untrusted_change.status = "changed-without-new-hash".into();
    let unchanged =
        session_repository::sync_sessions(&pool, vec![untrusted_change.clone()], user_id)
            .await
            .expect("trusted hash comparison should succeed");
    assert_eq!(unchanged[0].status, SyncStatus::Unchanged);
    let stored_status: String = sqlx::query_scalar("SELECT status FROM sessions WHERE id = $1")
        .bind(older_session_id)
        .fetch_one(&pool)
        .await?;
    assert_eq!(stored_status, "completed");

    untrusted_change.metadata_hash = metadata_hash('c');
    let first_new_lap_id = test_uuid(24);
    let second_new_lap_id = test_uuid(25);
    untrusted_change.laps = vec![older_request.laps[0].clone(), older_request.laps[1].clone()];
    untrusted_change.laps[0].id = second_new_lap_id;
    untrusted_change.laps[1].id = first_new_lap_id;
    untrusted_change.laps[0].lap_number = 7;
    untrusted_change.laps[1].lap_number = 7;

    let updated = session_repository::sync_sessions(&pool, vec![untrusted_change], user_id)
        .await
        .expect("metadata update should succeed");
    assert_eq!(updated[0].status, SyncStatus::Updated);
    assert_eq!(lap_count(&pool, high_lap_id).await?, 0);
    assert_eq!(lap_count(&pool, low_lap_id).await?, 0);

    let stored = session_repository::get_session_by_id(&pool, older_session_id)
        .await?
        .expect("updated session should exist");
    assert_eq!(stored.session.session.status, "changed-without-new-hash");
    assert_eq!(stored.laps[0].id, first_new_lap_id);
    assert_eq!(stored.laps[1].id, second_new_lap_id);

    Ok(())
}

#[sqlx::test]
async fn repository_resolves_setups_and_visibility_separately(pool: PgPool) -> sqlx::Result<()> {
    let owner_id = create_user(&pool, "setup-link-owner").await?;
    let setup_owner_id = create_user(&pool, "private-setup-owner").await?;
    let setup_id = test_uuid(30);
    let session_id = test_uuid(31);
    let lap_id = test_uuid(32);

    let mut request = typed_request(&session_payload(
        session_id,
        &[lap_id],
        &metadata_hash('d'),
        false,
    ));
    request.laps[0].setup_id = Some(setup_id);

    let created = session_repository::upsert_session_with_laps(&pool, request.clone(), owner_id)
        .await
        .expect("missing setup should resolve to null");
    assert_eq!(created.status, SyncStatus::Created);
    assert_eq!(stored_setup_id(&pool, lap_id).await?, None);

    create_setup(&pool, setup_id, setup_owner_id, false).await?;
    let relinked = session_repository::upsert_session_with_laps(&pool, request.clone(), owner_id)
        .await
        .expect("newly available setup should be linked");
    assert_eq!(relinked.status, SyncStatus::Updated);
    assert_eq!(stored_setup_id(&pool, lap_id).await?, Some(setup_id));

    let unchanged = session_repository::upsert_session_with_laps(&pool, request.clone(), owner_id)
        .await
        .expect("resolved link retry should be unchanged");
    assert_eq!(unchanged.status, SyncStatus::Unchanged);

    request.is_public = true;
    let visibility_update =
        session_repository::upsert_session_with_laps(&pool, request.clone(), owner_id)
            .await
            .expect("visibility-only sync should update");
    assert_eq!(visibility_update.status, SyncStatus::Updated);
    assert_eq!(visibility_update.metadata_hash, metadata_hash('d'));
    assert!(visibility_update.is_public);

    Ok(())
}

#[sqlx::test]
async fn repository_bulk_failure_rolls_back_all_writes(pool: PgPool) -> sqlx::Result<()> {
    let user_id = create_user(&pool, "rollback-owner").await?;
    let first_session_id = test_uuid(40);
    let second_session_id = test_uuid(41);
    let duplicate_lap_id = test_uuid(42);

    let error = session_repository::sync_sessions(
        &pool,
        vec![
            typed_request(&session_payload(
                first_session_id,
                &[duplicate_lap_id],
                &metadata_hash('a'),
                false,
            )),
            typed_request(&session_payload(
                second_session_id,
                &[duplicate_lap_id],
                &metadata_hash('b'),
                false,
            )),
        ],
        user_id,
    )
        .await
        .expect_err("duplicate lap primary key should fail inside the transaction");

    assert!(matches!(error, SaveSessionError::Database(_)));
    assert_eq!(session_count(&pool, first_session_id).await?, 0);
    assert_eq!(session_count(&pool, second_session_id).await?, 0);
    assert_eq!(lap_count(&pool, duplicate_lap_id).await?, 0);

    Ok(())
}

#[sqlx::test]
async fn repository_handles_empty_missing_and_supporting_lap_edges(
    pool: PgPool,
) -> sqlx::Result<()> {
    assert!(session_repository::get_all_sessions(&pool).await?.is_empty());
    assert!(
        session_repository::get_all_sessions_by_user(&pool, Uuid::new_v4())
            .await?
            .is_none()
    );
    assert!(
        session_repository::get_session_by_id(&pool, Uuid::new_v4())
            .await?
            .is_none()
    );

    let user_id = create_user(&pool, "repository-edge-owner").await?;
    let empty_session_id = test_uuid(43);
    let empty_request = typed_request(&session_payload(
        empty_session_id,
        &[],
        &metadata_hash('d'),
        false,
    ));
    session_repository::upsert_session_with_laps(&pool, empty_request, user_id)
        .await
        .expect("session without laps should be stored");

    let all_sessions = session_repository::get_all_sessions(&pool).await?;
    assert_eq!(all_sessions.len(), 1);
    assert_eq!(all_sessions[0].session.session.id, empty_session_id);
    assert!(all_sessions[0].laps.is_empty());

    let self_supported_session_id = test_uuid(44);
    let first_lap_id = test_uuid(45);
    let mut self_supported = session_payload(
        self_supported_session_id,
        &[first_lap_id],
        &metadata_hash('e'),
        false,
    );
    set_supporting_laps(&mut self_supported, &[first_lap_id]);
    session_repository::upsert_session_with_laps(
        &pool,
        typed_request(&self_supported),
        user_id,
    )
        .await
        .expect("submitted lap should be accepted as supporting evidence");

    let replacement_lap_id = test_uuid(46);
    let mut replacement = session_payload(
        self_supported_session_id,
        &[replacement_lap_id],
        &metadata_hash('f'),
        false,
    );
    set_supporting_laps(&mut replacement, &[first_lap_id]);
    session_repository::upsert_session_with_laps(&pool, typed_request(&replacement), user_id)
        .await
        .expect("existing lap from the same session should be accepted");

    let target_session_id = test_uuid(47);
    let target_lap_id = test_uuid(48);
    let mut target = typed_request(&session_payload(
        target_session_id,
        &[target_lap_id],
        &metadata_hash('1'),
        false,
    ));
    target.game_id = Uuid::parse_str(OTHER_GAME_ID).unwrap();
    target.layout_id = Uuid::parse_str(OTHER_TRACK_LAYOUT_ID).unwrap();
    target.car_id = OTHER_CAR_ID.into();
    session_repository::upsert_session_with_laps(&pool, target.clone(), user_id)
        .await
        .expect("incompatible target fixture should be stored");

    let source_session_id = test_uuid(49);
    let mut source = session_payload(
        source_session_id,
        &[test_uuid(50)],
        &metadata_hash('2'),
        false,
    );
    set_supporting_laps(&mut source, &[target_lap_id]);
    target.metadata_hash = metadata_hash('3');
    target.laps.clear();

    let error = session_repository::sync_sessions(
        &pool,
        vec![typed_request(&source), target],
        user_id,
    )
        .await
        .expect_err("incompatible supporting session should be rejected");
    assert!(matches!(error, SaveSessionError::IncompatibleSupportingLap));
    assert_eq!(session_count(&pool, source_session_id).await?, 0);

    Ok(())
}

#[sqlx::test]
async fn routes_enforce_authentication_origin_and_json_contract(pool: PgPool) -> sqlx::Result<()> {
    let user_id = create_user(&pool, "route-guard-owner").await?;
    let token = create_auth_session(&pool, user_id, "route-guard-token").await?;
    let app = test_app(pool);
    let payload = session_payload(test_uuid(50), &[test_uuid(51)], &metadata_hash('a'), false);

    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/sync",
            None,
            true,
            Some(&json!([payload.clone()])),
        ))
        .await
        .expect("unauthenticated request should complete");
    assert_error(response, StatusCode::UNAUTHORIZED, "UNAUTHENTICATED", None).await;

    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/upsert",
            Some(&token),
            false,
            Some(&payload),
        ))
        .await
        .expect("origin-less request should complete");
    assert_error(response, StatusCode::FORBIDDEN, "ORIGIN_NOT_ALLOWED", None).await;

    let response = app.clone()
        .oneshot(raw_request(
            Method::POST,
            "/sessions/upsert",
            Some(&token),
            true,
            "{",
        ))
        .await
        .expect("malformed JSON request should complete");
    assert_error(response, StatusCode::BAD_REQUEST, "INVALID_REQUEST", None).await;

    let mut telemetry_payload = payload.clone();
    telemetry_payload["telemetry"] = json!([]);
    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/upsert",
            Some(&token),
            true,
            Some(&telemetry_payload),
        ))
        .await
        .expect("telemetry request should complete");
    assert_error(response, StatusCode::BAD_REQUEST, "INVALID_REQUEST", None).await;

    let mut malformed_hash = payload;
    malformed_hash["metadataHash"] = json!("ABC123");
    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/upsert",
            Some(&token),
            true,
            Some(&malformed_hash),
        ))
        .await
        .expect("malformed hash request should complete");
    assert_error(response, StatusCode::BAD_REQUEST, "INVALID_REQUEST", None).await;

    let response = app.clone()
        .oneshot(json_request(
            Method::GET,
            "/sessions/not-a-uuid",
            None,
            false,
            None,
        ))
        .await
        .expect("malformed path request should complete");
    assert_error(
        response,
        StatusCode::BAD_REQUEST,
        "VALIDATION_ERROR",
        Some("sessionId"),
    )
    .await;

    let response = app.clone()
        .oneshot(json_request(
            Method::GET,
            "/sessions/me/manifest",
            None,
            false,
            None,
        ))
        .await
        .expect("unauthenticated manifest request should complete");
    assert_error(response, StatusCode::UNAUTHORIZED, "UNAUTHENTICATED", None).await;

    let response = app.clone()
        .oneshot(json_request(
            Method::GET,
            "/sessions",
            Some(&token),
            false,
            None,
        ))
        .await
        .expect("admin placeholder request should complete");
    assert_error(response, StatusCode::UNAUTHORIZED, "UNAUTHENTICATED", None).await;

    Ok(())
}

#[sqlx::test]
async fn routes_reject_duplicate_ids_and_invalid_relationship_fields(
    pool: PgPool,
) -> sqlx::Result<()> {
    let user_id = create_user(&pool, "validation-owner").await?;
    let token = create_auth_session(&pool, user_id, "validation-token").await?;
    let app = test_app(pool);

    let duplicate_session =
        session_payload(test_uuid(55), &[test_uuid(56)], &metadata_hash('a'), false);
    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/sync",
            Some(&token),
            true,
            Some(&json!([duplicate_session.clone(), duplicate_session])),
        ))
        .await
        .unwrap();
    assert_error(
        response,
        StatusCode::BAD_REQUEST,
        "VALIDATION_ERROR",
        Some("id"),
    )
    .await;

    let duplicate_lap_id = test_uuid(57);
    let first = session_payload(
        test_uuid(58),
        &[duplicate_lap_id],
        &metadata_hash('b'),
        false,
    );
    let second = session_payload(
        test_uuid(59),
        &[duplicate_lap_id],
        &metadata_hash('c'),
        false,
    );
    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/sync",
            Some(&token),
            true,
            Some(&json!([first, second])),
        ))
        .await
        .unwrap();
    assert_error(
        response,
        StatusCode::BAD_REQUEST,
        "VALIDATION_ERROR",
        Some("laps"),
    )
    .await;

    for (field, expected_field, value) in [
        ("gameId", "gameId", json!(Uuid::new_v4())),
        ("layoutId", "layoutId", json!(Uuid::new_v4())),
        ("carId", "carId", json!("missing-car")),
    ] {
        let mut invalid = session_payload(
            Uuid::new_v4(),
            &[Uuid::new_v4()],
            &metadata_hash('d'),
            false,
        );
        invalid[field] = value;
        let response = app.clone()
            .oneshot(json_request(
                Method::POST,
                "/sessions/upsert",
                Some(&token),
                true,
                Some(&invalid),
            ))
            .await
            .unwrap();
        assert_error(
            response,
            StatusCode::BAD_REQUEST,
            "VALIDATION_ERROR",
            Some(expected_field),
        )
        .await;
    }

    let mut malformed_supporting_lap =
        session_payload(test_uuid(64), &[test_uuid(65)], &metadata_hash('e'), false);
    malformed_supporting_lap["analysisFeedback"] = json!([{
        "feedback_type": "braking",
        "message": "Brake earlier",
        "corner": null,
        "severity": null,
        "confidence": 0.8,
        "estimated_time_loss": null,
        "evidence": null,
        "supporting_lap_ids": ["not-a-uuid"],
        "track_position_start": null,
        "track_position_end": null
    }]);
    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/upsert",
            Some(&token),
            true,
            Some(&malformed_supporting_lap),
        ))
        .await
        .unwrap();
    assert_error(
        response,
        StatusCode::BAD_REQUEST,
        "VALIDATION_ERROR",
        Some("supporting_lap_ids"),
    )
    .await;

    let response = app
        .oneshot(json_request(
            Method::GET,
            &format!("/sessions/user/{}", Uuid::new_v4()),
            None,
            false,
            None,
        ))
        .await
        .unwrap();
    assert_error(response, StatusCode::NOT_FOUND, "USER_NOT_FOUND", None).await;

    Ok(())
}

#[sqlx::test]
async fn routes_support_single_bulk_manifest_and_ordered_responses(
    pool: PgPool,
) -> sqlx::Result<()> {
    let user_id = create_user(&pool, "sync-route-owner").await?;
    let token = create_auth_session(&pool, user_id, "sync-route-token").await?;
    let app = test_app(pool.clone());
    let older_session_id = test_uuid(60);
    let newer_session_id = test_uuid(61);
    let high_lap_id = test_uuid(69);
    let low_lap_id = test_uuid(62);

    let mut older_payload = session_payload(
        older_session_id,
        &[high_lap_id, low_lap_id],
        &metadata_hash('a'),
        false,
    );
    older_payload["startedAt"] = json!("2026-10-10T10:00:00Z");
    older_payload["endedAt"] = json!("2026-10-10T11:00:00Z");
    older_payload["laps"][0]["lapNumber"] = json!(1);
    older_payload["laps"][1]["lapNumber"] = json!(1);

    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/upsert",
            Some(&token),
            true,
            Some(&older_payload),
        ))
        .await
        .expect("single upsert should complete");
    assert_eq!(response.status(), StatusCode::OK);

    let body = response_json(response).await;
    assert_eq!(body["results"][0]["status"], "created");

    let mut newer_payload = session_payload(
        newer_session_id,
        &[test_uuid(63)],
        &metadata_hash('b'),
        false,
    );
    newer_payload["startedAt"] = json!("2026-10-11T10:00:00Z");
    newer_payload["endedAt"] = json!("2026-10-11T11:00:00Z");
    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/sync",
            Some(&token),
            true,
            Some(&json!([older_payload, newer_payload])),
        ))
        .await
        .expect("bulk sync should complete");
    assert_eq!(response.status(), StatusCode::OK);

    let body = response_json(response).await;
    assert_eq!(body["results"][0]["id"], older_session_id.to_string());
    assert_eq!(body["results"][0]["status"], "unchanged");
    assert_eq!(body["results"][1]["id"], newer_session_id.to_string());
    assert_eq!(body["results"][1]["status"], "created");

    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/sync",
            Some(&token),
            true,
            Some(&json!([])),
        ))
        .await
        .expect("empty bulk sync should complete");
    assert_eq!(response_json(response).await["results"], json!([]));

    let response = app.clone()
        .oneshot(json_request(
            Method::GET,
            "/sessions/me/manifest",
            Some(&token),
            false,
            None,
        ))
        .await
        .expect("manifest request should complete");
    assert_eq!(response.status(), StatusCode::OK);

    let manifest = response_json(response).await;
    assert_eq!(manifest[0]["id"], newer_session_id.to_string());
    assert_eq!(manifest[1]["id"], older_session_id.to_string());
    assert!(manifest[0].get("laps").is_none());
    assert!(manifest[0].get("userId").is_none());
    assert!(manifest[0].get("analysisMetrics").is_none());

    let response = app
        .oneshot(json_request(
            Method::GET,
            "/sessions/me",
            Some(&token),
            false,
            None,
        ))
        .await
        .expect("own sessions request should complete");
    let sessions = response_json(response).await;

    assert_eq!(sessions[0]["id"], newer_session_id.to_string());
    assert_eq!(sessions[1]["id"], older_session_id.to_string());
    assert_eq!(sessions[1]["laps"][0]["id"], low_lap_id.to_string());
    assert_eq!(sessions[1]["laps"][1]["id"], high_lap_id.to_string());
    assert_eq!(sessions[1]["userId"], user_id.to_string());
    assert_eq!(sessions[1]["username"], "sync-route-owner");
    assert!(sessions[1].get("telemetry").is_none());
    assert!(sessions[1]["laps"][0].get("sessionId").is_none());
    assert!(sessions[1]["laps"][0].get("telemetry").is_none());

    Ok(())
}

#[sqlx::test]
async fn routes_enforce_visibility_and_allow_sync_to_override_patch(
    pool: PgPool,
) -> sqlx::Result<()> {
    let owner_id = create_user(&pool, "visibility-owner").await?;
    let viewer_id = create_user(&pool, "visibility-viewer").await?;
    let owner_token = create_auth_session(&pool, owner_id, "visibility-owner-token").await?;
    let viewer_token = create_auth_session(&pool, viewer_id, "visibility-viewer-token").await?;
    let private_session_id = test_uuid(70);
    let public_session_id = test_uuid(71);
    let private_payload = session_payload(
        private_session_id,
        &[test_uuid(72)],
        &metadata_hash('a'),
        false,
    );
    let public_payload = session_payload(
        public_session_id,
        &[test_uuid(73)],
        &metadata_hash('b'),
        true,
    );

    session_repository::sync_sessions(
        &pool,
        vec![
            typed_request(&private_payload),
            typed_request(&public_payload),
        ],
        owner_id,
    )
        .await
        .expect("visibility fixtures should be inserted");

    let app = test_app(pool.clone());

    assert_eq!(
        app.clone()
            .oneshot(json_request(
                Method::GET,
                &format!("/sessions/{private_session_id}"),
                Some(&owner_token),
                false,
                None,
            ))
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    for token in [None, Some(viewer_token.as_str()), Some("expired-token")] {
        assert_eq!(
            app.clone()
                .oneshot(json_request(
                    Method::GET,
                    &format!("/sessions/{private_session_id}"),
                    token,
                    false,
                    None,
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
    }

    let public = response_json(
        app.clone()
            .oneshot(json_request(
                Method::GET,
                "/sessions/public",
                None,
                false,
                None,
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(public.as_array().unwrap().len(), 1);
    assert_eq!(public[0]["id"], public_session_id.to_string());

    let owner_view = response_json(
        app.clone()
            .oneshot(json_request(
                Method::GET,
                &format!("/sessions/user/{owner_id}"),
                Some(&owner_token),
                false,
                None,
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(owner_view.as_array().unwrap().len(), 2);

    let viewer_view = response_json(
        app.clone()
            .oneshot(json_request(
                Method::GET,
                &format!("/sessions/user/{owner_id}"),
                Some(&viewer_token),
                false,
                None,
            ))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(viewer_view.as_array().unwrap().len(), 1);

    let response = app.clone()
        .oneshot(json_request(
            Method::PATCH,
            &format!("/sessions/{private_session_id}/visibility"),
            Some(&viewer_token),
            true,
            Some(&json!({ "isPublic": true })),
        ))
        .await
        .unwrap();
    assert_error(response, StatusCode::NOT_FOUND, "SESSION_NOT_FOUND", None).await;

    let response = app.clone()
        .oneshot(json_request(
            Method::PATCH,
            &format!("/sessions/{private_session_id}/visibility"),
            Some(&owner_token),
            true,
            Some(&json!({ "isPublic": true })),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response_json(response).await["isPublic"].as_bool().unwrap());
    assert_eq!(
        stored_hash(&pool, private_session_id).await?,
        metadata_hash('a')
    );

    assert_eq!(
        app.clone()
            .oneshot(json_request(
                Method::GET,
                &format!("/sessions/{private_session_id}"),
                Some("expired-token"),
                false,
                None,
            ))
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/upsert",
            Some(&owner_token),
            true,
            Some(&private_payload),
        ))
        .await
        .unwrap();
    assert_eq!(
        response_json(response).await["results"][0]["status"],
        "updated"
    );
    assert_eq!(
        app.oneshot(json_request(
            Method::GET,
            &format!("/sessions/{private_session_id}"),
            Some(&viewer_token),
            false,
            None,
        ))
        .await
        .unwrap()
        .status(),
        StatusCode::NOT_FOUND
    );

    Ok(())
}

#[sqlx::test]
async fn routes_reject_foreign_session_and_lap_collisions(pool: PgPool) -> sqlx::Result<()> {
    let owner_id = create_user(&pool, "collision-owner").await?;
    let attacker_id = create_user(&pool, "collision-attacker").await?;
    let attacker_token = create_auth_session(&pool, attacker_id, "collision-token").await?;
    let session_id = test_uuid(80);
    let lap_id = test_uuid(81);
    let owner_payload = session_payload(session_id, &[lap_id], &metadata_hash('a'), false);

    session_repository::upsert_session_with_laps(&pool, typed_request(&owner_payload), owner_id)
        .await
        .expect("owner fixture should be inserted");

    let app = test_app(pool.clone());

    let mut colliding_session = owner_payload.clone();
    colliding_session["metadataHash"] = json!(metadata_hash('b'));
    let response = app
        .clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/upsert",
            Some(&attacker_token),
            true,
            Some(&colliding_session),
        ))
        .await
        .unwrap();
    assert_error(response, StatusCode::NOT_FOUND, "SESSION_NOT_FOUND", None).await;
    assert_eq!(stored_hash(&pool, session_id).await?, metadata_hash('a'));

    let colliding_lap_session_id = test_uuid(82);
    let colliding_lap = session_payload(
        colliding_lap_session_id,
        &[lap_id],
        &metadata_hash('c'),
        false,
    );
    let response = app
        .oneshot(json_request(
            Method::POST,
            "/sessions/upsert",
            Some(&attacker_token),
            true,
            Some(&colliding_lap),
        ))
        .await
        .unwrap();
    assert_error(
        response,
        StatusCode::BAD_REQUEST,
        "VALIDATION_ERROR",
        Some("laps"),
    )
    .await;
    assert_eq!(session_count(&pool, colliding_lap_session_id).await?, 0);

    Ok(())
}

#[sqlx::test]
async fn routes_validate_reference_laps(pool: PgPool) -> sqlx::Result<()> {
    let user_id = create_user(&pool, "reference-route-owner").await?;
    let token = create_auth_session(&pool, user_id, "reference-route-token").await?;
    let app = test_app(pool.clone());
    let session_id = test_uuid(90);
    let lap_id = test_uuid(91);
    let mut valid = session_payload(session_id, &[lap_id], &metadata_hash('a'), false);
    valid["referenceLapId"] = json!(lap_id);

    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/upsert",
            Some(&token),
            true,
            Some(&valid),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let response = app.clone()
        .oneshot(json_request(
            Method::GET,
            &format!("/sessions/{session_id}"),
            Some(&token),
            false,
            None,
        ))
        .await
        .unwrap();
    assert_eq!(
        response_json(response).await["referenceLapId"],
        lap_id.to_string()
    );

    let mut invalid = session_payload(test_uuid(92), &[test_uuid(93)], &metadata_hash('b'), false);
    invalid["referenceLapId"] = json!(test_uuid(94));
    let response = app
        .oneshot(json_request(
            Method::POST,
            "/sessions/upsert",
            Some(&token),
            true,
            Some(&invalid),
        ))
        .await
        .unwrap();
    assert_error(
        response,
        StatusCode::BAD_REQUEST,
        "VALIDATION_ERROR",
        Some("referenceLapId"),
    )
    .await;

    Ok(())
}

#[sqlx::test]
async fn routes_validate_and_preserve_supporting_laps(pool: PgPool) -> sqlx::Result<()> {
    let owner_id = create_user(&pool, "support-owner").await?;
    let other_id = create_user(&pool, "support-other").await?;
    let owner_token = create_auth_session(&pool, owner_id, "support-owner-token").await?;
    let compatible_session_id = test_uuid(100);
    let compatible_lap_id = test_uuid(101);
    let incompatible_session_id = test_uuid(102);
    let incompatible_lap_id = test_uuid(103);
    let foreign_session_id = test_uuid(104);
    let foreign_lap_id = test_uuid(105);

    let compatible = typed_request(&session_payload(
        compatible_session_id,
        &[compatible_lap_id],
        &metadata_hash('a'),
        false,
    ));
    let mut incompatible = typed_request(&session_payload(
        incompatible_session_id,
        &[incompatible_lap_id],
        &metadata_hash('b'),
        false,
    ));
    incompatible.game_id = Uuid::parse_str(OTHER_GAME_ID).unwrap();
    incompatible.layout_id = Uuid::parse_str(OTHER_TRACK_LAYOUT_ID).unwrap();
    incompatible.car_id = OTHER_CAR_ID.into();
    let foreign_request = typed_request(&session_payload(
        foreign_session_id,
        &[foreign_lap_id],
        &metadata_hash('c'),
        false,
    ));

    session_repository::sync_sessions(&pool, vec![compatible, incompatible], owner_id)
        .await
        .expect("owner supporting fixtures should be inserted");
    session_repository::upsert_session_with_laps(&pool, foreign_request, other_id)
        .await
        .expect("foreign supporting fixture should be inserted");

    let app = test_app(pool.clone());

    let unknown_lap_id = test_uuid(106);
    let accepted_session_id = test_uuid(107);
    let mut accepted = session_payload(
        accepted_session_id,
        &[test_uuid(108)],
        &metadata_hash('d'),
        false,
    );
    set_supporting_laps(&mut accepted, &[compatible_lap_id, unknown_lap_id]);

    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/upsert",
            Some(&owner_token),
            true,
            Some(&accepted),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let stored_feedback: Value =
        sqlx::query_scalar("SELECT analysis_feedback FROM sessions WHERE id = $1")
            .bind(accepted_session_id)
            .fetch_one(&pool)
            .await?;
    assert_eq!(
        stored_feedback[0]["supporting_lap_ids"][1],
        unknown_lap_id.to_string()
    );

    let response = app.clone()
        .oneshot(json_request(
            Method::GET,
            &format!("/sessions/{accepted_session_id}"),
            Some(&owner_token),
            false,
            None,
        ))
        .await
        .unwrap();
    assert_eq!(
        response_json(response).await["analysisFeedback"][0]["supporting_lap_ids"][1],
        unknown_lap_id.to_string()
    );

    for (supporting_lap_id, expected_field) in [
        (foreign_lap_id, "supporting_lap_ids"),
        (incompatible_lap_id, "supporting_lap_ids"),
    ] {
        let mut rejected = session_payload(
            Uuid::new_v4(),
            &[Uuid::new_v4()],
            &metadata_hash('e'),
            false,
        );
        set_supporting_laps(&mut rejected, &[supporting_lap_id]);

        let response = app.clone()
            .oneshot(json_request(
                Method::POST,
                "/sessions/upsert",
                Some(&owner_token),
                true,
                Some(&rejected),
            ))
            .await
            .unwrap();
        assert_error(
            response,
            StatusCode::BAD_REQUEST,
            "VALIDATION_ERROR",
            Some(expected_field),
        )
        .await;
    }

    let source_session_id = test_uuid(109);
    let target_session_id = test_uuid(110);
    let target_lap_id = test_uuid(111);
    let mut source = session_payload(
        source_session_id,
        &[test_uuid(112)],
        &metadata_hash('f'),
        false,
    );

    set_supporting_laps(&mut source, &[target_lap_id]);
    let target = session_payload(
        target_session_id,
        &[target_lap_id],
        &metadata_hash('1'),
        false,
    );

    let response = app.clone()
        .oneshot(json_request(
            Method::POST,
            "/sessions/sync",
            Some(&owner_token),
            true,
            Some(&json!([source.clone(), target.clone()])),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let mut target_without_lap = target;
    target_without_lap["metadataHash"] = json!(metadata_hash('2'));
    target_without_lap["laps"] = json!([]);

    let response = app
        .oneshot(json_request(
            Method::POST,
            "/sessions/sync",
            Some(&owner_token),
            true,
            Some(&json!([source, target_without_lap])),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(lap_count(&pool, target_lap_id).await?, 0);

    let stored_feedback: Value =
        sqlx::query_scalar("SELECT analysis_feedback FROM sessions WHERE id = $1")
            .bind(source_session_id)
            .fetch_one(&pool)
            .await?;
    assert_eq!(
        stored_feedback[0]["supporting_lap_ids"][0],
        target_lap_id.to_string()
    );

    Ok(())
}

#[sqlx::test]
async fn routes_delete_only_owned_sessions_and_cascade_laps(pool: PgPool) -> sqlx::Result<()> {
    let owner_id = create_user(&pool, "delete-owner").await?;
    let other_id = create_user(&pool, "delete-other").await?;
    let owner_token = create_auth_session(&pool, owner_id, "delete-owner-token").await?;
    let other_token = create_auth_session(&pool, other_id, "delete-other-token").await?;
    let first_session_id = test_uuid(120);
    let second_session_id = test_uuid(121);
    let third_session_id = test_uuid(122);
    let first_lap_id = test_uuid(123);
    let second_lap_id = test_uuid(124);
    let third_lap_id = test_uuid(125);

    session_repository::sync_sessions(
        &pool,
        vec![
            typed_request(&session_payload(
                first_session_id,
                &[first_lap_id],
                &metadata_hash('a'),
                false,
            )),
            typed_request(&session_payload(
                second_session_id,
                &[second_lap_id],
                &metadata_hash('b'),
                false,
            )),
            typed_request(&session_payload(
                third_session_id,
                &[third_lap_id],
                &metadata_hash('c'),
                false,
            )),
        ],
        owner_id,
    )
    .await
    .expect("delete fixtures should be inserted");

    let app = test_app(pool.clone());

    let response = app.clone()
        .oneshot(json_request(
            Method::DELETE,
            &format!("/sessions/{first_session_id}"),
            Some(&other_token),
            true,
            None,
        ))
        .await
        .unwrap();
    assert_error(response, StatusCode::NOT_FOUND, "SESSION_NOT_FOUND", None).await;

    let response = app.clone()
        .oneshot(json_request(
            Method::DELETE,
            &format!("/sessions/{first_session_id}"),
            Some(&owner_token),
            true,
            None,
        ))
        .await
        .unwrap();

    let deleted = response_json(response).await;
    assert_eq!(deleted["results"][0]["status"], "deleted");
    assert_eq!(lap_count(&pool, first_lap_id).await?, 0);

    let response = app
        .oneshot(json_request(
            Method::DELETE,
            "/sessions/me",
            Some(&owner_token),
            true,
            None,
        ))
        .await
        .unwrap();

    let deleted = response_json(response).await;
    let ids: Vec<&str> = deleted["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|result| result["id"].as_str().unwrap())
        .collect();
    
    let mut expected = vec![second_session_id.to_string(), third_session_id.to_string()];
    expected.sort();
    assert_eq!(ids, expected.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(lap_count(&pool, second_lap_id).await?, 0);
    assert_eq!(lap_count(&pool, third_lap_id).await?, 0);

    Ok(())
}


/* Helper functions for testing */

/**
 * Asserts that a specific column in a database table has the expected data type and
 * UDT (user-defined type) name.
 */
fn assert_column(
    columns: &HashMap<(String, String), (String, String)>,
    table: &str,
    column: &str,
    data_type: &str,
    udt_name: &str,
) {
    assert_eq!(
        columns.get(&(table.to_string(), column.to_string())),
        Some(&(data_type.to_string(), udt_name.to_string()))
    );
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
        frontend_origins: vec![FRONTEND_ORIGIN.to_string()],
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
 * Creates a new authentication session for the given user with the specified token in the database.
 * Returns the token.
 */
async fn create_auth_session(pool: &PgPool, user_id: Uuid, token: &str) -> sqlx::Result<String> {
    sqlx::query(
        r#"
        INSERT INTO auth_sessions (token_hash, user_id, expires_at)
        VALUES ($1, $2, NOW() + INTERVAL '1 hour')
        "#,
    )
        .bind(security::hash_session_token(token))
        .bind(user_id)
        .execute(pool)
        .await?;

    Ok(token.to_string())
}

/**
 * Creates a new setup in the database with the given setup ID, user ID and visibility.
 */
async fn create_setup(
    pool: &PgPool,
    setup_id: Uuid,
    user_id: Uuid,
    is_public: bool,
) -> sqlx::Result<()> {
    sqlx::query(
        r#"
        INSERT INTO setups (
            id, name, user_id, game_id, track_id, conditions,
            values_hash, created_at, last_updated_at, is_public
        )
        VALUES ($1, 'Session test setup', $2, $3, $4, 'Dry', 'test-hash', NOW(), NOW(), $5)
        "#,
    )
        .bind(setup_id)
        .bind(user_id)
        .bind(Uuid::parse_str(GAME_ID).unwrap())
        .bind(Uuid::parse_str(TRACK_ID).unwrap())
        .bind(is_public)
        .execute(pool)
        .await?;

    Ok(())
}

/**
 * Creates a JSON payload representing a session with the given session ID, lap IDs,
 * metadata hash and visibility.
 */
fn session_payload(
    session_id: Uuid,
    lap_ids: &[Uuid],
    metadata_hash: &str,
    is_public: bool,
) -> Value {
    let laps: Vec<Value> = lap_ids
        .iter()
        .enumerate()
        .map(|(index, lap_id)| {
            json!({
                "id": lap_id,
                "lapNumber": index as i32 + 1,
                "lapTime": 91_000_i64 + index as i64,
                "sector1Time": 30_000_i64,
                "sector2Time": 30_500_i64,
                "sector3Time": 30_500_i64 + index as i64,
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
            })
        })
        .collect();

    json!({
        "id": session_id,
        "gameId": GAME_ID,
        "layoutId": TRACK_LAYOUT_ID,
        "carId": CAR_ID,
        "status": "completed",
        "length": 3_600_000_i64,
        "sessionType": "practice",
        "isOnline": false,
        "startedAt": "2026-10-12T16:00:00Z",
        "endedAt": "2026-10-12T17:00:00Z",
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
        "analysisFeedback": [],
        "metadataHash": metadata_hash,
        "isPublic": is_public,
        "laps": laps
    })
}

/**
 * Converts a JSON payload into a typed `SessionUpsertRequest` object.
 */
fn typed_request(payload: &Value) -> SessionUpsertRequest {
    serde_json::from_value(payload.clone()).expect("test payload should deserialize")
}

/**
 * Sets the supporting lap IDs for the analysis feedback in the given JSON payload.
 */
fn set_supporting_laps(payload: &mut Value, supporting_lap_ids: &[Uuid]) {
    payload["analysisFeedback"] = json!([AnalysisFeedback {
        feedback_type: "braking".into(),
        message: "Brake earlier".into(),
        corner: Some(1),
        severity: Some("medium".into()),
        confidence: 0.8,
        estimated_time_loss: Some(120),
        evidence: Some("late braking".into()),
        supporting_lap_ids: supporting_lap_ids.iter().map(Uuid::to_string).collect(),
        track_position_start: Some(0.1),
        track_position_end: Some(0.2),
    }]);
}

/**
 * Creates a JSON request for the given HTTP method, URI, session token, include origin flag
 * and JSON body.
 */
fn json_request(
    method: Method,
    uri: &str,
    session_token: Option<&str>,
    include_origin: bool,
    body: Option<&Value>,
) -> Request<Body> {
    let body = body.map(serde_json::to_vec).transpose().unwrap();
    request(method, uri, session_token, include_origin, body)
}

/**
 * Creates a raw HTTP request for the given HTTP method, URI, session token, include origin flag
 * and raw string body.
 */
fn raw_request(
    method: Method,
    uri: &str,
    session_token: Option<&str>,
    include_origin: bool,
    body: &str,
) -> Request<Body> {
    let body = Some(body.as_bytes().to_vec());
    request(method, uri, session_token, include_origin, body)
}

/**
 * Creates a low-level HTTP request for the given HTTP method, URI, session token, include origin flag
 * and optional raw body as a vector of bytes.
 */
fn request(
    method: Method,
    uri: &str,
    session_token: Option<&str>,
    include_origin: bool,
    body: Option<Vec<u8>>,
) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(uri);

    if let Some(session_token) = session_token {
        builder = builder.header(header::COOKIE, format!("{COOKIE_NAME}={session_token}"));
    }
    if include_origin {
        builder = builder.header(header::ORIGIN, FRONTEND_ORIGIN);
    }
    if body.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }

    builder.body(body.map_or_else(Body::empty, Body::from))
        .expect("test request should be valid")
}

/**
 * Parses the response body as JSON and returns it as a `Value`.
 */
async fn response_json(response: Response) -> Value {
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should be readable");
    serde_json::from_slice(&body)
        .expect("response body should contain valid JSON")
}

/**
 * Asserts that the response contains the expected error with the given status, code and optional field.
 */
async fn assert_error(response: Response, status: StatusCode, code: &str, field: Option<&str>) {
    assert_eq!(response.status(), status);

    let body = response_json(response)
        .await;
    assert_eq!(body["error"]["code"], code);

    match field {
        Some(field) => assert_eq!(body["error"]["field"], field),
        None => assert!(body["error"].get("field").is_none()),
    }
}

/**
 * Returns the count of sessions with the given session ID from the database.
 */
async fn session_count(pool: &PgPool, session_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT COUNT(*) FROM sessions WHERE id = $1")
        .bind(session_id)
        .fetch_one(pool)
        .await
}
/**
 * Returns the count of laps with the given lap ID from the database.
 */
async fn lap_count(pool: &PgPool, lap_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT COUNT(*) FROM laps WHERE id = $1")
        .bind(lap_id)
        .fetch_one(pool)
        .await
}
/**
 * Returns the setup ID associated with the given lap from the database, if it exists.
 */
async fn stored_setup_id(pool: &PgPool, lap_id: Uuid) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT setup_id FROM laps WHERE id = $1")
        .bind(lap_id)
        .fetch_one(pool)
        .await
}
/**
 * Returns the metadata hash associated with the given session from the database.
 */
async fn stored_hash(pool: &PgPool, session_id: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar("SELECT metadata_hash FROM sessions WHERE id = $1")
        .bind(session_id)
        .fetch_one(pool)
        .await
}

/**
 * Generates a metadata hash consisting of 64 repeated characters.
 */
fn metadata_hash(character: char) -> String {
    character.to_string().repeat(64)
}

/**
 * Parses the given string as an RFC 3339 timestamp and returns it as a `DateTime<Utc>`.
 */
fn timestamp(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .expect("test timestamp should be valid")
        .with_timezone(&Utc)
}

/**
 * Generates a test UUID from the given 128-bit value.
 */
fn test_uuid(value: u128) -> Uuid {
    Uuid::from_u128(value)
}
