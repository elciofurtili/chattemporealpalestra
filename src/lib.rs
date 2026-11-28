pub mod assets;
pub mod protocol;
pub mod routes;
pub mod state;
pub mod ws;

use std::sync::Arc;

use axum::{
    Router,
    routing::{get, post},
};

use crate::state::AppState;

pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(assets::index_page))
        .route("/sala/{code}", get(assets::spectator_page))
        .route("/palestrante/{code}", get(assets::speaker_page))
        .route("/telao/{code}", get(assets::screen_page))
        .route("/static/css/app.css", get(assets::app_css))
        .route("/static/js/common.js", get(assets::common_js))
        .route("/static/js/home.js", get(assets::home_js))
        .route("/static/js/spectator.js", get(assets::spectator_js))
        .route("/static/js/speaker.js", get(assets::speaker_js))
        .route("/static/js/screen.js", get(assets::screen_js))
        .route("/health", get(routes::health))
        .route("/api/rooms", post(routes::create_room))
        .route("/api/rooms/{code}", get(routes::get_room_info))
        .route(
            "/api/rooms/{code}/verify-speaker",
            post(routes::verify_speaker),
        )
        .route("/ws/spectator/{code}", get(ws::ws_spectator))
        .route("/ws/speaker/{code}", get(ws::ws_speaker))
        .route("/ws/screen/{code}", get(ws::ws_screen))
        .with_state(state)
}
