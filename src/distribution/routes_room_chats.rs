use crate::{
    chats,
    chats::handler_rm::{chat_room, rm_router},
    chats::models::RoomChat,
};
use axum::{Router, routing::get};
use std::sync::Arc;

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![
        ("room", include_str!("../../tps/chats/room.html")),
        (
            "dialogue_owner",
            include_str!("../../tps/chats/dialogue_owner.html"),
        ),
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
                        .post(chats::handlers::post_del_dialogue),
                )
                .route(
                    "/del-dialogue/{p_int}",
                    get(chats::handlers::get_del_dialogue),
                ),
        )
        .with_state(state)
}
