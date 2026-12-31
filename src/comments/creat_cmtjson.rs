//! Страницы комментариев хранилища `cmtjson` (jsonb-массив).
//! Тонкая обёртка над едиными страницами pages_jsonb.rs: отличается только
//! конфигурация (хранилище, шаблоны, префикс адреса). Зеркало creat_dict.rs.

use axum::{
    Extension,
    extract::{Form, OriginalUri, Path, State},
    http::header::HeaderMap,
    response::Response,
};
use std::sync::Arc;

use crate::{
    auth::models::AuthRedis,
    comments::models::{FormJson, FormUpdateCmt},
    comments::pages_jsonb::{self, Pages},
    comments::store::Store,
    common::Templates,
};

const P: Pages = Pages {
    store: Store::CmtJson,
    list_tpl: "cmtjson",
    upd_tpl: "update_cmt",
    base: "/creat-cmtjson",
};

pub async fn get_creat_cmt(
    headers: HeaderMap,
    Path((tab, to_id)): Path<(String, i32)>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    pages_jsonb::get_creat_cmt(&P, headers, tab, to_id, &i, &templates).await
}

pub async fn post_creat_cmt(
    headers: HeaderMap,
    Path((tab, to_id)): Path<(String, i32)>,
    State(i): State<Arc<AuthRedis>>,
    OriginalUri(original_uri): OriginalUri,
    Form(f): Form<FormJson>,
) -> Response {
    pages_jsonb::post_creat_cmt(&P, headers, tab, to_id, &i, original_uri.path(), f).await
}

pub async fn get_update_cmt(
    headers: HeaderMap,
    Path((tab, to_id, cid)): Path<(String, i32, i32)>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    pages_jsonb::get_update_cmt(&P, headers, tab, to_id, cid, &i, &templates).await
}

pub async fn post_update_cmt(
    headers: HeaderMap,
    Path((tab, to_id, cid)): Path<(String, i32, i32)>,
    State(i): State<Arc<AuthRedis>>,
    Form(f): Form<FormUpdateCmt>,
) -> Response {
    pages_jsonb::post_update_cmt(&P, headers, tab, to_id, cid, &i, f).await
}

pub async fn get_cmt_del(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    pages_jsonb::get_cmt_del(headers, &i, &templates).await
}

pub async fn post_cmt_del(
    headers: HeaderMap,
    Path((tab, to_id, cid)): Path<(String, i32, i32)>,
    State(i): State<Arc<AuthRedis>>,
) -> Response {
    pages_jsonb::post_cmt_del(&P, headers, tab, to_id, cid, &i).await
}