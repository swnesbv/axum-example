use axum::{Router, routing::get};
use std::sync::Arc;

use crate::{auth::models::AuthRedis, subscriptions};

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "creat_subscriptions",
            include_str!("../../tps/subscriptions/creat.html"),
        ),
        (
            "groups_subscriptions",
            include_str!("../../tps/subscriptions/groups.html"),
        ),
        (
            "ssc_owner",
            include_str!("../../tps/subscriptions/ssc_owner.html"),
        ),
        (
            "ssc_to_user",
            include_str!("../../tps/subscriptions/ssc_to_user.html"),
        ),
    ]
}
pub fn rt(state: Arc<AuthRedis>) -> Router {
    Router::new()
        .nest(
            "/subscriptions",
            Router::new()
                .route(
                    "/creat-group",
                    get(subscriptions::creat::get_creat_group)
                        .post(subscriptions::creat::post_creat_group),
                )
                .route(
                    "/groups",
                    get(subscriptions::handlers::get_groups)
                        .post(subscriptions::creat::post_ssc_group),
                )
                .route("/ssc-owner", get(subscriptions::handlers::get_owner_ssc))
                .route(
                    "/ssc-to-user",
                    get(subscriptions::handlers::get_to_user)
                        .post(subscriptions::handlers::post_resolution_user),
                ),
        )
        .with_state(state)
}
