use axum::{Router, routing::get};
use std::sync::Arc;

use crate::{auth::models::AuthRedis, provision};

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
            "all_days",
            include_str!("../../tps/provision/all_days.html"),
        ),
        (
            "all_hours",
            include_str!("../../tps/provision/all_hours.html"),
        ),
        (
            "creat_days",
            include_str!("../../tps/provision/creat_days.html"),
        ),
        (
            "detail_days",
            include_str!("../../tps/provision/detail_days.html"),
        ),
        (
            "detail_hours",
            include_str!("../../tps/provision/detail_hours.html"),
        ),
        (
            "update_dates",
            include_str!("../../tps/provision/update_dates.html"),
        ),
        (
            "creat_hours",
            include_str!("../../tps/provision/creat_hours.html"),
        ),
        (
            "update_hours",
            include_str!("../../tps/provision/update_hours.html"),
        ),
    ]
}
pub fn rt(state: Arc<AuthRedis>) -> Router {
    Router::new()
        .nest(
            "/provision",
            Router::new()
                .route("/all-days", get(provision::handlers::get_all_days))
                .route("/all-hours", get(provision::handlers::get_all_hours))
                .route(
                    "/creat-days",
                    get(provision::creat::get_creat_days).post(provision::creat::post_creat_days),
                )
                .route(
                    "/update-days/{prv_id}",
                    get(provision::creat::get_update_days).post(provision::creat::post_update_days),
                )
                .route(
                    "/detail-days/{prv_id}",
                    get(provision::handlers::get_detail_days)
                        .post(provision::handlers::post_detail_days),
                )
                .route("/delete-days/{prv_id}", get(provision::creat::get_del_days))
                .route(
                    "/creat-hours",
                    get(provision::creat::get_creat_hours).post(provision::creat::post_creat_hours),
                )
                .route(
                    "/update-hours/{prv_id}",
                    get(provision::creat::get_update_hours)
                        .post(provision::creat::post_update_hours),
                )
                .route(
                    "/detail-hours/{prv_id}",
                    get(provision::handlers::get_detail_hours)
                        .post(provision::handlers::post_detail_hours),
                )
                .route(
                    "/delete-hours/{prv_id}",
                    get(provision::creat::get_del_hours),
                ),
        )
        .with_state(state)
}
