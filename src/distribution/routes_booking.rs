use axum::{Router, routing::get};
use std::sync::Arc;

use crate::{auth::models::AuthRedis, booking};

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "st_en_date",
            include_str!("../../tps/element/st_en_date.html"),
        ),
        (
            "st_en_hour",
            include_str!("../../tps/element/st_en_hour.html"),
        ),
        (
            "all_booking",
            include_str!("../../tps/booking/all_booking.html"),
        ),
        (
            "matching_days",
            include_str!("../../tps/booking/matching_days.html"),
        ),
        (
            "matching_hours",
            include_str!("../../tps/booking/matching_hours.html"),
        ),
        (
            "search_days",
            include_str!("../../tps/booking/search_days.html"),
        ),
        (
            "search_hours",
            include_str!("../../tps/booking/search_hours.html"),
        ),
    ]
}
pub fn rt(state: Arc<AuthRedis>) -> Router {
    Router::new()
        .nest(
            "/booking",
            Router::new()
                .route("/all-booking", get(booking::handlers::bkg_all))
                .route(
                    "/matching-days",
                    get(booking::handlers::get_matching_days)
                        .post(booking::creat::post_matching_days),
                )
                .route(
                    "/search-days",
                    get(booking::handlers::get_search_days).post(booking::creat::post_search_days),
                )
                .route(
                    "/matching-hours",
                    get(booking::handlers::get_matching_hours)
                        .post(booking::creat::post_matching_hours),
                )
                .route(
                    "/search-hours",
                    get(booking::handlers::get_search_hours)
                        .post(booking::creat::post_search_hours),
                ),
        )
        .with_state(state)
}
