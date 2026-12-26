use axum::{Router, routing::get};
use std::sync::Arc;

use crate::{auth::models::AuthRedis, profile};

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![("index", include_str!("../../tps/index.html"))]
}

pub fn rt(state: Arc<AuthRedis>) -> Router {
    Router::new()
        .route("/", get(profile::handlers::index))
        .with_state(state)
}
