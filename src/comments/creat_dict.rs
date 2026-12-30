//! Страницы комментариев в хранилище `dict` (jsonb-словарь) для ЛЮБОЙ
//! таблицы с колонкой dict: таблица — из URL ({tab}), список таких таблиц —
//! в dict::tab_ok. Зеркало creat_cmtjson.rs: отличаются шаблоны
//! ("dict"/"update_dict"), ключ контекста ("dict") и адреса ("/creat-dict/...").

use axum::{
    Extension,
    extract::{Form, OriginalUri, Path, State},
    http::header::HeaderMap,
    response::{IntoResponse, Redirect, Response},
};
use std::sync::Arc;
use tera::Context;

use crate::{
    auth::models::AuthRedis,
    comments::dict::{all_cmt, creat_cmt, del_cmt, id_cmt, update_cmt},
    comments::handlers::{auth_msg, auth_page, err_page, render, show_del},
    comments::models::{FormJson, FormUpdateCmt},
    comments::views::tab_name,
    common::Templates,
    photo::repository::add_msg,
};

pub async fn get_creat_cmt(
    headers: HeaderMap,
    Path((tab, to_id)): Path<(String, i32)>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match auth_page(&i, headers, &templates, "dict").await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return err_page(&templates, "dict", "bad table").into_response();
    };
    let dict = match all_cmt(i.pool.clone(), to_id, tab).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "dict", &e.unwrap_or_else(|| "db error".into()))
                .into_response();
        }
    };
    let mut ctx = Context::new();
    ctx.insert("t", &t);
    ctx.insert("dict", &dict);
    render(&templates, "dict", &ctx).into_response()
}

pub async fn post_creat_cmt(
    headers: HeaderMap,
    Path((tab, to_id)): Path<(String, i32)>,
    State(i): State<Arc<AuthRedis>>,
    OriginalUri(original_uri): OriginalUri,
    Form(f): Form<FormJson>,
) -> Response {
    let t = match auth_msg(&i, headers).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return add_msg("bad table".into(), "danger".into(), "/account/login".into()).await;
    };
    if let Err(e) = creat_cmt(i.pool.clone(), to_id, t.id, t.email, t.username, f, tab).await {
        return add_msg(
            e.unwrap_or_else(|| "db error".into()),
            "danger".into(),
            original_uri.path().into(),
        )
        .await;
    }
    Redirect::to(original_uri.path()).into_response()
}

pub async fn get_update_cmt(
    headers: HeaderMap,
    Path((tab, to_id, cid)): Path<(String, i32, i32)>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match auth_page(&i, headers, &templates, "update_dict").await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return err_page(&templates, "update_dict", "bad table").into_response();
    };
    let cmt = match id_cmt(i.pool.clone(), to_id, t.id, cid, tab).await {
        Ok(c) => c,
        Err(e) => {
            return err_page(&templates, "update_dict", &e.unwrap_or_else(|| "db error".into()))
                .into_response();
        }
    };
    let mut ctx = Context::new();
    ctx.insert("t", &t);
    ctx.insert("i", &cmt);
    render(&templates, "update_dict", &ctx).into_response()
}

pub async fn post_update_cmt(
    headers: HeaderMap,
    Path((tab, to_id, cid)): Path<(String, i32, i32)>,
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
    let back = format!("/creat-dict/{tab}/{to_id}");
    if let Err(e) = update_cmt(i.pool.clone(), to_id, t.id, cid, f, tab).await {
        return add_msg(e.unwrap_or_else(|| "db error".into()), "danger".into(), back).await;
    }
    Redirect::to(&back).into_response()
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
    Path((tab, to_id, cid)): Path<(String, i32, i32)>,
    State(i): State<Arc<AuthRedis>>,
) -> Response {
    let t = match auth_msg(&i, headers).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return add_msg("bad table".into(), "danger".into(), "/account/login".into()).await;
    };
    let back = format!("/creat-dict/{tab}/{to_id}");
    if let Err(e) = del_cmt(i.pool.clone(), to_id, t.id, cid, tab).await {
        return add_msg(e.unwrap_or_else(|| "db error".into()), "danger".into(), back).await;
    }
    Redirect::to(&back).into_response()
}