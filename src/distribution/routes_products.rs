use axum::{Router, routing::get};
use std::sync::Arc;

use crate::{auth::models::AuthRedis, products};

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "slider_products",
            include_str!("../../tps/element/slider_products.html"),
        ),
        ("all_products", include_str!("../../tps/products/all.html")),
        (
            "user_products",
            include_str!("../../tps/products/user_products.html"),
        ),
        (
            "creat_products",
            include_str!("../../tps/products/creat.html"),
        ),
        (
            "select_products",
            include_str!("../../tps/products/select.html"),
        ),
        (
            "categories_products",
            include_str!("../../tps/products/categories.html"),
        ),
        ("cts_products", include_str!("../../tps/products/cts.html")),
        (
            "detail_products",
            include_str!("../../tps/products/detail.html"),
        ),
    ]
}
pub fn rt(state: Arc<AuthRedis>) -> Router {
    Router::new()
        .nest(
            "/products",
            Router::new()
                .route(
                    "/creat",
                    get(products::creat::get_creat).post(products::creat::post_creat),
                )
                .route("/all", get(products::handlers::get_all))
                .route("/user-products", get(products::handlers::get_user_products))
                .route(
                    "/select",
                    get(products::handlers::get_select).post(products::handlers::post_select),
                )
                .route("/categories/{i}", get(products::handlers::get_categories))
                .route("/cts/{i}", get(products::handlers::get_cts))
                // комментарии создаются единым POST /cmt/{tab}/{key}
                .route("/detail/{id}", get(products::handlers::get_detail)),
        )
        .with_state(state)
}
