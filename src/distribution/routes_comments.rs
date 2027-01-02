//! Единые маршруты комментариев (одно хранилище — comments JSONB):
//! {tab} — таблица из views::TABS (для users принимается и "user"),
//! {key} — username или числовой id записи, {cid} — id комментария.

use axum::{Router, routing::get};
use std::sync::Arc;

use crate::{auth::models::AuthRedis, comments::handlers};

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![
        ("cmt", include_str!("../../tps/comments/cmt.html")),
        (
            "update_cmt",
            include_str!("../../tps/comments/update_cmt.html"),
        ),
        ("cmt_del", include_str!("../../tps/comments/cmt_del.html")),
    ]
}

pub fn rt(state: Arc<AuthRedis>) -> Router {
    Router::new()
        .route(
            "/cmt/{tab}/{key}",
            get(handlers::get_cmt).post(handlers::post_cmt),
        )
        .route(
            "/cmt/{tab}/{key}/{cid}/update",
            get(handlers::get_update_cmt).post(handlers::post_update_cmt),
        )
        .route(
            "/cmt/{tab}/{key}/{cid}/del",
            get(handlers::get_del_cmt).post(handlers::post_del_cmt),
        )
        .with_state(state)
}
