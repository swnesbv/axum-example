use std::sync::Arc;
use axum::{routing::get, Router};

use crate::{
    purchases,
    auth::models::{AuthRedis}
};

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![
        ("all_purchases", include_str!("../../tps/purchases/all.html")),
        ("order", include_str!("../../tps/purchases/order.html"))
    ]
}
pub fn rt(state: Arc<AuthRedis>) -> Router {
    Router::new()
        .nest(
            "/purchases",
            Router::new()
                .route(
                    "/order/{id}",
                    get(purchases::order::get_order)
                    .post(purchases::order::post_order),
                )
        )
        .with_state(state)
}
