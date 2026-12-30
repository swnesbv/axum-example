//! Числовой вход в единые обработчики комментариев (handlers.rs) для ВСЕХ
//! таблиц: ключ записи строго i32, таблица — из URL ({tab}). Отдельной логики
//! нет — те же помощники и сценарии; отличается только тип ключа (Key::Id).

use axum::{
    Extension,
    extract::{Form, Path, State},
    http::header::HeaderMap,
    response::{IntoResponse, Response},
};
use std::sync::Arc;

use crate::{
    auth::models::AuthRedis,
    comments::handlers::{
        apply_del, apply_update, auth_msg, auth_page, detail_url, err_page, show_del, show_update,
    },
    comments::models::FormUpdateCmt,
    comments::views::{Key, tab_name},
    common::Templates,
    photo::repository::add_msg,
};

pub async fn get_update_id_cmt(
    headers: HeaderMap,
    Path((tab, name_id, cid)): Path<(String, i32, String)>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match auth_page(&i, headers, &templates, "update_cmt").await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return err_page(&templates, "update_cmt", "bad table").into_response();
    };
    show_update(&i, &t, tab, Key::Id(name_id), &cid, &templates).await
}

pub async fn get_cmt_del(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match auth_page(&i, headers, &templates, "cmt_del").await {
        Ok(t) => t,
        Err(r) => return r,
    };
    show_del(&t, &templates).await
}

pub async fn post_cmt_del(
    headers: HeaderMap,
    Path((tab, name_id, cid)): Path<(String, i32, String)>,
    State(i): State<Arc<AuthRedis>>,
) -> Response {
    let t = match auth_msg(&i, headers).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return add_msg("bad table".into(), "danger".into(), "/account/login".into()).await;
    };
    let back = detail_url(tab, &name_id.to_string());
    apply_del(&i, &t, tab, Key::Id(name_id), &cid, &back).await
}

pub async fn post_update_cmt(
    headers: HeaderMap,
    Path((tab, name_id, cid)): Path<(String, i32, String)>,
    State(i): State<Arc<AuthRedis>>,
    Form(f): Form<FormUpdateCmt>,
) -> Response {
    let t = match auth_msg(&i, headers).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return add_msg("bad table".into(), "danger".into(), "/account/login".into()).await;
    };
    let back = detail_url(tab, &name_id.to_string());
    apply_update(&i, &t, tab, Key::Id(name_id), &cid, f, &back).await
}