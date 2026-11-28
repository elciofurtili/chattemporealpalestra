use axum::{
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};

const INDEX_HTML: &str = include_str!("../static/index.html");
const SPECTATOR_HTML: &str = include_str!("../static/spectator.html");
const SPEAKER_HTML: &str = include_str!("../static/speaker.html");
const SCREEN_HTML: &str = include_str!("../static/screen.html");
const APP_CSS: &str = include_str!("../static/css/app.css");
const COMMON_JS: &str = include_str!("../static/js/common.js");
const HOME_JS: &str = include_str!("../static/js/home.js");
const SPECTATOR_JS: &str = include_str!("../static/js/spectator.js");
const SPEAKER_JS: &str = include_str!("../static/js/speaker.js");
const SCREEN_JS: &str = include_str!("../static/js/screen.js");

fn asset_response(content_type: &'static str, body: &'static str) -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

pub async fn index_page() -> Response {
    asset_response("text/html; charset=utf-8", INDEX_HTML)
}

pub async fn spectator_page() -> Response {
    asset_response("text/html; charset=utf-8", SPECTATOR_HTML)
}

pub async fn speaker_page() -> Response {
    asset_response("text/html; charset=utf-8", SPEAKER_HTML)
}

pub async fn screen_page() -> Response {
    asset_response("text/html; charset=utf-8", SCREEN_HTML)
}

pub async fn app_css() -> Response {
    asset_response("text/css; charset=utf-8", APP_CSS)
}

pub async fn common_js() -> Response {
    asset_response("application/javascript; charset=utf-8", COMMON_JS)
}

pub async fn home_js() -> Response {
    asset_response("application/javascript; charset=utf-8", HOME_JS)
}

pub async fn spectator_js() -> Response {
    asset_response("application/javascript; charset=utf-8", SPECTATOR_JS)
}

pub async fn speaker_js() -> Response {
    asset_response("application/javascript; charset=utf-8", SPEAKER_JS)
}

pub async fn screen_js() -> Response {
    asset_response("application/javascript; charset=utf-8", SCREEN_JS)
}
