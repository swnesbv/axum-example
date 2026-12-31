use axum::{Router, routing::get};
use std::sync::Arc;

use crate::{
    auth::models::AuthRedis, schedule

};

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "all_schedule",
            include_str!("../../tps/schedule/all_schedule.html"),
        ),
        (
            "all_recording",
            include_str!("../../tps/schedule/all_recording.html"),
        ),
        (
            "creat_schedule",
            include_str!("../../tps/schedule/creat.html"),
        ),
        (
            "select_schedule",
            include_str!("../../tps/schedule/select.html"),
        ),
        (
            "places_schedule",
            include_str!("../../tps/schedule/places.html"),
        ),
        (
            "detail_schedule",
            include_str!("../../tps/schedule/detail_schedule.html"),
        ),
        (
            "cmt_dict",
            include_str!("../../tps/element/cmt_dict.html"),
        )
    ]
}
pub fn rt(state: Arc<AuthRedis>) -> Router {
    Router::new()
        .nest(
            "/schedule",
            Router::new()
                .route(
                    "/creat",
                    get(schedule::creat::get_creat).post(schedule::creat::post_creat),
                )
                .route("/all-sch", get(schedule::handlers::get_all_sch))
                .route("/all-recording", get(schedule::handlers::get_all_recording))
                .route("/detail/{id}", get(schedule::handlers::get_detail).post(schedule::handlers::post_creat_cmt))
                .route(
                    "/select",
                    get(schedule::handlers::get_select).post(schedule::handlers::post_select),
                )
                .route(
                    "/places",
                    get(schedule::handlers::get_places).post(schedule::handlers::post_places),
                ),
        )
        .with_state(state)
}
