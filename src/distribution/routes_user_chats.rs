use crate::{chats, chats::models::UserChat};
use axum::{Router, routing::get};
use std::sync::Arc;

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![
        ("public", include_str!("../../tps/chats/public.html")),
        (
            "public_owner",
            include_str!("../../tps/chats/public_owner.html"),
        ),
    ]
}
pub fn rt(state: Arc<UserChat>) -> Router {
    Router::new()
        .nest(
            "/public-chat",
            Router::new()
                // ws
                .route("/us", get(chats::handler_us::us_router))
                .route("/chats-users", get(chats::handler_us::chat_user))
                .route(
                    "/public-owner",
                    get(chats::handlers::get_public_owner).post(chats::handlers::post_del_public),
                )
                .route("/del-public/{p_int}", get(chats::handlers::get_del_public)),
        )
        .with_state(state)
}
