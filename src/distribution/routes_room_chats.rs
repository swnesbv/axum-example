use std::sync::Arc;
use axum::{routing::get, Router};
use crate::{
    chats,
    chats::handler_rm::{rm_router, chat_room},
    chats::models::{RoomChat},
};

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![
        ("room", include_str!("../../tps/chats/room.html")),
        ("dialogue_owner", include_str!("../../tps/chats/dialogue_owner.html"))
    ]
}
pub fn rt(state: Arc<RoomChat>) -> Router {
    Router::new()
        .nest(
            "/chat-room",
            Router::new()
                // ws
                .route("/rm/{c_int}", get(rm_router))
                .route("/room/{c_int}", get(chat_room))
                .route(
                    "/dialogue-owner",
                    get(chats::handlers::get_dialogue_owner)
                    .post(chats::handlers::post_del_dialogue)
                )
                .route(
                    "/del-dialogue",
                    get(chats::handlers::get_del_dialogue))
        )
        .with_state(state)
}
