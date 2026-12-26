use axum::{Router, routing::get};
use std::sync::Arc;

use crate::{auth::models::AuthRedis, photo::creat, photo::handlers};

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![
        ("creat_photo", include_str!("../../tps/photo/creat.html")),
        ("photo", include_str!("../../tps/photo/photo.html")),
        ("photo_zip", include_str!("../../tps/photo/photo_zip.html")),
        (
            "slider_photo",
            include_str!("../../tps/photo/slider_photo.html"),
        ),
        (
            "collections",
            include_str!("../../tps/photo/collections.html"),
        ),
        (
            "update_slider",
            include_str!("../../tps/photo/update_slider.html"),
        ),
    ]
}

pub fn rt(state: Arc<AuthRedis>) -> Router {
    Router::new()
        .route("/photo", get(creat::get_photo).post(creat::post_photo_user))
        .route(
            "/creat-slider",
            get(creat::get_creat_slider).post(creat::post_creat_slider),
        )
        .route(
            "/photo-zip",
            get(creat::get_photo_zip).post(creat::post_collections_zip),
        )
        .route("/collections", get(handlers::get_collections))
        .route("/photo-zip/{id}", get(handlers::get_slider_photo))
        .route(
            "/update-slider/{id}/product/{to_product}",
            get(handlers::get_update_slider).post(handlers::post_update_slider),
        )
        .with_state(state)
}
