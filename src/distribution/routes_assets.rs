use axum::Router;
use std::path::PathBuf;
use tower_http::services::ServeDir;

pub fn build_rt() -> Router {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("static/assets");
    Router::new().nest_service("/assets", ServeDir::new(dir))
}
