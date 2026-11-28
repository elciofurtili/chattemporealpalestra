use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde_json::json;

use crate::{
    protocol::{
        CreateRoomRequest, CreateRoomResponse, RoomInfoResponse, VerifySpeakerRequest,
        VerifySpeakerResponse,
    },
    state::AppState,
};

pub async fn health() -> impl IntoResponse {
    (StatusCode::OK, Json(json!({ "status": "ok" })))
}

pub async fn create_room(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateRoomRequest>,
) -> impl IntoResponse {
    match state.create_room(payload.title, payload.code, payload.speaker_key) {
        Ok(room) => {
            tracing::info!(code = %room.code, "Sala criada em memória");
            let resp = CreateRoomResponse {
                code: room.code.clone(),
                title: room.title(),
                speaker_key: room.speaker_key.clone(),
            };
            (StatusCode::CREATED, Json(json!(resp))).into_response()
        }
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": err })),
        )
            .into_response(),
    }
}

pub async fn get_room_info(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> impl IntoResponse {
    match state.get_room(&code) {
        Some(room) if !room.is_closed() => {
            let resp = RoomInfoResponse {
                code: room.code.clone(),
                title: room.title(),
                active: true,
            };
            (StatusCode::OK, Json(json!(resp))).into_response()
        }
        _ => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Sala não encontrada ou já encerrada." })),
        )
            .into_response(),
    }
}

pub async fn verify_speaker(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
    Json(payload): Json<VerifySpeakerRequest>,
) -> impl IntoResponse {
    let Some(room) = state.get_room(&code) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Sala não encontrada ou já encerrada." })),
        )
            .into_response();
    };

    if room.is_closed() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Esta palestra já foi encerrada." })),
        )
            .into_response();
    }

    if !room.verify_speaker_key(&payload.speaker_key) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Chave do palestrante inválida." })),
        )
            .into_response();
    }

    let resp = VerifySpeakerResponse {
        valid: true,
        code: room.code.clone(),
        title: room.title(),
    };
    (StatusCode::OK, Json(json!(resp))).into_response()
}
