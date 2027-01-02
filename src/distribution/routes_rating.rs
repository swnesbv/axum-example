//! Общие маршруты рейтинга: {tab} — сущность из rating::models::TABS, {key} — id записи.

use axum::{Router, routing::get};
use std::sync::Arc;

use crate::{auth::models::AuthRedis, rating::handlers};

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![("rating", include_str!("../../tps/element/rating.html"))]
}

pub fn rt(state: Arc<AuthRedis>) -> Router {
    Router::new()
        .route("/rating/{tab}", get(handlers::get_batch))
        .route(
            "/rating/{tab}/{key}",
            get(handlers::get_one)
                .post(handlers::post_vote)
                .delete(handlers::delete_vote),
        )
        .with_state(state)
}
