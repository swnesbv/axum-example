//! Единые HTTP-страницы jsonb-хранилищ (cmtjson/dict): список+создание,
//! правка, «мягкое» удаление. Конфигурация Pages задаёт хранилище, шаблоны
//! и префикс адреса; creat_cmtjson.rs и creat_dict.rs — тонкие обёртки.
//! Права — общий can_edit (автор или admin), как в обработчиках массива.

use axum::{
    http::header::HeaderMap,
    response::{IntoResponse, Redirect, Response},
};
use tera::{Context, Tera};

use crate::{
    auth::models::AuthRedis,
    comments::handlers::{auth_msg, auth_page, can_edit, err_page, render, show_del},
    comments::models::{FormJson, FormUpdateCmt},
    comments::store::{self, Store},
    comments::views::tab_name,
    photo::repository::add_msg,
};

/// Конфигурация страниц конкретного jsonb-хранилища.
#[derive(Clone, Copy)]
pub struct Pages {
    pub store: Store,
    pub list_tpl: &'static str,
    pub upd_tpl: &'static str,
    pub base: &'static str,
}

/// Страница списка комментариев + форма создания.
pub async fn get_creat_cmt(
    p: &Pages,
    headers: HeaderMap,
    tab: String,
    to_id: i32,
    i: &AuthRedis,
    templates: &Tera,
) -> Response {
    let t = match auth_page(i, headers, templates, p.list_tpl).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return err_page(templates, p.list_tpl, "bad table").into_response();
    };
    if !p.store.tab_ok(tab) {
        return err_page(templates, p.list_tpl, "bad table").into_response();
    }
    let cmt = match store::all_cmt(i.pool.clone(), to_id, tab, p.store).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(templates, p.list_tpl, &e.unwrap_or_else(|| "db error".into()))
                .into_response();
        }
    };
    let mut ctx = Context::new();
    ctx.insert("t", &t);
    ctx.insert("cmt", &cmt);
    ctx.insert("tab", tab);
    render(templates, p.list_tpl, &ctx).into_response()
}

/// Создание комментария (форма msg), редирект на ту же страницу.
pub async fn post_creat_cmt(
    p: &Pages,
    headers: HeaderMap,
    tab: String,
    to_id: i32,
    i: &AuthRedis,
    back_path: &str,
    f: FormJson,
) -> Response {
    let t = match auth_msg(i, headers).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return add_msg("bad table".into(), "danger".into(), "/account/login".into()).await;
    };
    if let Err(e) = store::creat_cmt(i.pool.clone(), to_id, t.id, t.email, f, tab, p.store).await {
        return add_msg(
            e.unwrap_or_else(|| "db error".into()),
            "danger".into(),
            back_path.into(),
        )
        .await;
    }
    Redirect::to(back_path).into_response()
}

/// Страница правки: загрузить комментарий, проверить права (автор или admin).
pub async fn get_update_cmt(
    p: &Pages,
    headers: HeaderMap,
    tab: String,
    to_id: i32,
    cid: i32,
    i: &AuthRedis,
    templates: &Tera,
) -> Response {
    let t = match auth_page(i, headers, templates, p.upd_tpl).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return err_page(templates, p.upd_tpl, "bad table").into_response();
    };
    if !p.store.tab_ok(tab) {
        return err_page(templates, p.upd_tpl, "bad table").into_response();
    }
    let cmt = match store::id_cmt(i.pool.clone(), to_id, &cid.to_string(), tab, p.store).await {
        Ok(c) => c,
        Err(e) => {
            return err_page(templates, p.upd_tpl, &e.unwrap_or_else(|| "db error".into()))
                .into_response();
        }
    };
    if !can_edit(&t, cmt.user_id) {
        return err_page(templates, p.upd_tpl, "forbidden").into_response();
    }
    let mut ctx = Context::new();
    ctx.insert("t", &t);
    ctx.insert("i", &cmt);
    render(templates, p.upd_tpl, &ctx).into_response()
}

/// Правка комментария, редирект на страницу списка хранилища.
pub async fn post_update_cmt(
    p: &Pages,
    headers: HeaderMap,
    tab: String,
    to_id: i32,
    cid: i32,
    i: &AuthRedis,
    f: FormUpdateCmt,
) -> Response {
    let t = match auth_msg(i, headers).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return add_msg("bad table".into(), "danger".into(), "/account/login".into()).await;
    };
    let back = format!("{}/{tab}/{to_id}", p.base);
    if !p.store.tab_ok(tab) {
        return add_msg("bad table".into(), "danger".into(), back).await;
    }
    let cmt = match store::id_cmt(i.pool.clone(), to_id, &cid.to_string(), tab, p.store).await {
        Ok(c) => c,
        Err(e) => {
            return add_msg(e.unwrap_or_else(|| "db error".into()), "danger".into(), back).await;
        }
    };
    if !can_edit(&t, cmt.user_id) {
        return add_msg("forbidden".into(), "danger".into(), back).await;
    }
    if let Err(e) =
        store::update_cmt(i.pool.clone(), to_id, &cid.to_string(), f, tab, p.store).await
    {
        return add_msg(e.unwrap_or_else(|| "db error".into()), "danger".into(), back).await;
    }
    Redirect::to(&back).into_response()
}

/// Страница подтверждения удаления (общая для всех хранилищ).
pub async fn get_cmt_del(headers: HeaderMap, i: &AuthRedis, templates: &Tera) -> Response {
    let t = match auth_page(i, headers, templates, "cmt_del").await {
        Ok(t) => t,
        Err(r) => return r,
    };
    show_del(&t, templates).await
}

/// «Мягкое» удаление комментария, редирект на страницу списка хранилища.
pub async fn post_cmt_del(
    p: &Pages,
    headers: HeaderMap,
    tab: String,
    to_id: i32,
    cid: i32,
    i: &AuthRedis,
) -> Response {
    let t = match auth_msg(i, headers).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return add_msg("bad table".into(), "danger".into(), "/account/login".into()).await;
    };
    let back = format!("{}/{tab}/{to_id}", p.base);
    if !p.store.tab_ok(tab) {
        return add_msg("bad table".into(), "danger".into(), back).await;
    }
    let cmt = match store::id_cmt(i.pool.clone(), to_id, &cid.to_string(), tab, p.store).await {
        Ok(c) => c,
        Err(e) => {
            return add_msg(e.unwrap_or_else(|| "db error".into()), "danger".into(), back).await;
        }
    };
    if !can_edit(&t, cmt.user_id) {
        return add_msg("forbidden".into(), "danger".into(), back).await;
    }
    if let Err(e) = store::del_cmt(i.pool.clone(), to_id, &cid.to_string(), tab, p.store).await {
        return add_msg(e.unwrap_or_else(|| "db error".into()), "danger".into(), back).await;
    }
    Redirect::to(&back).into_response()
}