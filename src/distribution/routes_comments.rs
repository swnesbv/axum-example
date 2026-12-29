use axum::{Router, routing::get};
use std::sync::Arc;

use crate::{auth::models::AuthRedis, comments};

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "update_cmt",
            include_str!("../../tps/comments/update_cmt.html"),
        ),
        ("cmt_del", include_str!("../../tps/comments/cmt_del.html")),
        ("cmtjson", include_str!("../../tps/comments/cmtjson.html")),
        ("dict", include_str!("../../tps/comments/dict.html")),
        (
            "update_dict",
            include_str!("../../tps/comments/update_dict.html"),
        ),
    ]
}

pub fn rt(state: Arc<AuthRedis>) -> Router {
    Router::new()
        .route(
            "/update-cmt/user/{name}/cmt/{cid}",
            get(comments::handlers::get_update_cmt).post(comments::handlers::post_update_cmt),
        )
        .route(
            "/update-cmt/products/{name_id}/cmt/{cid}",
            get(comments::handlers_id::get_update_id_cmt).post(comments::handlers_id::post_update_cmt),
        )
        .route(
            "/del-cmt/user/{name}/cmt/{cid}",
            get(comments::handlers::get_cmt_del).post(comments::handlers::post_cmt_del),
        )
        .route(
            "/del-cmt/products/{name_id}/cmt/{cid}",
            get(comments::handlers_id::get_cmt_del).post(comments::handlers_id::post_cmt_del),
        )
        .route(
            "/creat-cmtjson/{to_id}",
            get(comments::creat_cmtjson::get_creat_cmt)
                .post(comments::creat_cmtjson::post_creat_cmt),
        )
        .route(
            "/update-cmtjson/user/{to_id}/cmt/{cid}",
            get(comments::creat_cmtjson::get_update_cmt)
                .post(comments::creat_cmtjson::post_update_cmt),
        )
        .route(
            "/del-cmtjson/user/{to_id}/cmt/{cid}",
            get(comments::creat_cmtjson::get_cmt_del).post(comments::creat_cmtjson::post_cmt_del),
        )
        .route(
            "/creat-dict/{to_id}",
            get(comments::creat_dict::get_creat_cmt).post(comments::creat_dict::post_creat_cmt),
        )
        .route(
            "/update-dict/user/{to_id}/cmt/{cid}",
            get(comments::creat_dict::get_update_cmt).post(comments::creat_dict::post_update_cmt),
        )
        .route(
            "/del-dict/user/{to_id}/cmt/{cid}",
            get(comments::creat_dict::get_cmt_del).post(comments::creat_dict::post_cmt_del),
        )
        .with_state(state)
}
