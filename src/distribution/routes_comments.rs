//! Единые маршруты комментариев: таблица — сегмент {tab} (например "user",
//! "products", "provision_d", ...), ключ записи — {key}/{name_id}/{to_id}.
//! Старые ссылки шаблонов (/update-cmt/user/..., /update-cmt/products/...,
//! /update-cmtjson/user/...) продолжают работать: {tab} принимает и "user".

use axum::{
    Router,
    routing::{get, post},
};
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
        // Массив comments: единые обработчики для всех таблиц.
        .route(
            "/update-cmt/{tab}/{key}/cmt/{cid}",
            get(comments::handlers::get_update_cmt).post(comments::handlers::post_update_cmt),
        )
        .route(
            "/del-cmt/{tab}/{key}/cmt/{cid}",
            get(comments::handlers::get_cmt_del).post(comments::handlers::post_cmt_del),
        )
        // Числовой вход (строгий i32) — то же ядро, любые таблицы.
        .route(
            "/update-cmt-id/{tab}/{name_id}/cmt/{cid}",
            get(comments::handlers_id::get_update_id_cmt)
                .post(comments::handlers_id::post_update_cmt),
        )
        .route(
            "/del-cmt-id/{tab}/{name_id}/cmt/{cid}",
            get(comments::handlers_id::get_cmt_del).post(comments::handlers_id::post_cmt_del),
        )
        // Создание комментария в массиве comments любой таблицы.
        .route("/creat-cmt/{tab}", post(comments::creat::post_creat_cmt))
        // Хранилище cmtjson.
        .route(
            "/creat-cmtjson/{tab}/{to_id}",
            get(comments::creat_cmtjson::get_creat_cmt)
                .post(comments::creat_cmtjson::post_creat_cmt),
        )
        .route(
            "/update-cmtjson/{tab}/{to_id}/cmt/{cid}",
            get(comments::creat_cmtjson::get_update_cmt)
                .post(comments::creat_cmtjson::post_update_cmt),
        )
        .route(
            "/del-cmtjson/{tab}/{to_id}/cmt/{cid}",
            get(comments::creat_cmtjson::get_cmt_del)
                .post(comments::creat_cmtjson::post_cmt_del),
        )
        // Хранилище dict.
        .route(
            "/creat-dict/{tab}/{to_id}",
            get(comments::creat_dict::get_creat_cmt).post(comments::creat_dict::post_creat_cmt),
        )
        .route(
            "/update-dict/{tab}/{to_id}/cmt/{cid}",
            get(comments::creat_dict::get_update_cmt)
                .post(comments::creat_dict::post_update_cmt),
        )
        .route(
            "/del-dict/{tab}/{to_id}/cmt/{cid}",
            get(comments::creat_dict::get_cmt_del).post(comments::creat_dict::post_cmt_del),
        )
        .with_state(state)
}