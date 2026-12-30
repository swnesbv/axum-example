//! Единые HTTP-обработчики комментариев в массиве `comments` для ВСЕХ таблиц.
//! Таблица берётся из URL ({tab} → views::tab_name), ключ записи — сегмент {key}:
//! для users это username, для остальных таблиц — числовой id.
//! Общие помощники (render, err_page, can_edit, auth_*, detail_url, show_*,
//! apply_*) используются также handlers_id, creat, creat_cmtjson, creat_dict.

use axum::{
    Extension,
    extract::{Form, Path, State},
    http::header::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{
    auth::models::{AuToken, AuthRedis},
    comments::models::FormUpdateCmt,
    comments::repository::{cmt_del, replace_cms},
    comments::views::{self, Key, tab_name},
    common::Templates,
    photo::repository::add_msg,
};

/// Рендер шаблона; ошибка шаблона — текстом, без паники.
pub(crate) fn render(t: &Tera, name: &str, ctx: &Context) -> Html<String> {
    Html(
        t.render(name, ctx)
            .unwrap_or_else(|e| format!("template error: {e}")),
    )
}

/// Страница с сообщением об ошибке.
pub(crate) fn err_page(t: &Tera, name: &str, msg: &str) -> Html<String> {
    let mut c = Context::new();
    c.insert("err", msg);
    render(t, name, &c)
}

/// Редактировать/удалять может автор комментария или admin.
pub(crate) fn can_edit(t: &AuToken, author_id: i32) -> bool {
    t.id == author_id || t.status.iter().any(|s| s == "admin")
}

/// Адрес страницы записи для редиректа после правки/удаления — по таблице.
/// Для таблиц без детальной страницы — их список.
pub(crate) fn detail_url(tab: &str, key: &str) -> String {
    match tab {
        "users" => format!("/account/user/{key}"),
        "products" => format!("/products/detail/{key}"),
        "provision_d" => format!("/provision/detail-days/{key}"),
        "provision_h" => format!("/provision/detail-hours/{key}"),
        "schedule" => format!("/schedule/detail/{key}"),
        "recording" => "/schedule/all-recording".to_string(),
        "purchases" => "/purchases/all".to_string(),
        "booking" => "/booking/all-booking".to_string(),
        "subscriptions" => "/subscriptions/ssc-owner".to_string(),
        "groups" => "/subscriptions/groups".to_string(),
        _ => "/".to_string(),
    }
}

/// Авторизация для GET-страниц: ошибка — на той же странице (err_page).
pub(crate) async fn auth_page(
    i: &AuthRedis,
    headers: HeaderMap,
    templates: &Tera,
    tpl: &str,
) -> Result<AuToken, Response> {
    match i.ctx(headers).await {
        Ok(Some(t)) => Ok(t),
        Ok(None) | Err(None) => Err(Redirect::to("/account/login").into_response()),
        Err(Some(e)) => Err(err_page(templates, tpl, &e).into_response()),
    }
}

/// Авторизация для POST: ошибка — flash-сообщение и редирект на логин.
pub(crate) async fn auth_msg(i: &AuthRedis, headers: HeaderMap) -> Result<AuToken, Response> {
    match i.ctx(headers).await {
        Ok(Some(t)) => Ok(t),
        Ok(None) | Err(None) => Err(Redirect::to("/account/login").into_response()),
        Err(Some(e)) => Err(add_msg(e, "danger".into(), "/account/login".into()).await),
    }
}

/// Ключ записи из сегмента URL: users — username, остальные — числовой id.
pub(crate) fn parse_key<'a>(tab: &str, key: &'a str) -> Result<Key<'a>, &'static str> {
    if tab == "users" {
        Ok(Key::Name(key))
    } else {
        key.parse::<i32>().map(Key::Id).map_err(|_| "bad id")
    }
}

/// Страница правки: загрузить комментарий любой таблицы, проверить права.
pub(crate) async fn show_update(
    i: &AuthRedis,
    t: &AuToken,
    tab: &str,
    key: Key<'_>,
    cid: &str,
    templates: &Tera,
) -> Response {
    let cmt = match views::id_cmt_key(i.pool.clone(), &key, cid, tab).await {
        Ok(c) => c,
        Err(e) => {
            return err_page(templates, "update_cmt", &e.unwrap_or_else(|| "db error".into()))
                .into_response();
        }
    };
    if !can_edit(t, cmt.user_id) {
        return err_page(templates, "update_cmt", "forbidden").into_response();
    }
    let mut ctx = Context::new();
    ctx.insert("t", t);
    ctx.insert("i", &cmt);
    render(templates, "update_cmt", &ctx).into_response()
}

/// Страница подтверждения удаления.
pub(crate) async fn show_del(t: &AuToken, templates: &Tera) -> Response {
    let mut ctx = Context::new();
    ctx.insert("t", t);
    render(templates, "cmt_del", &ctx).into_response()
}

/// Правка комментария любой таблицы: права автора, замена, редирект back.
pub(crate) async fn apply_update(
    i: &AuthRedis,
    t: &AuToken,
    tab: &str,
    key: Key<'_>,
    cid: &str,
    f: FormUpdateCmt,
    back: &str,
) -> Response {
    let cmt = match views::id_cmt_key(i.pool.clone(), &key, cid, tab).await {
        Ok(c) => c,
        Err(e) => {
            return add_msg(
                e.unwrap_or_else(|| "db error".into()),
                "danger".into(),
                back.into(),
            )
            .await;
        }
    };
    if !can_edit(t, cmt.user_id) {
        return add_msg("forbidden".into(), "danger".into(), back.into()).await;
    }
    if let Err(e) = replace_cms(i.pool.clone(), key, cid, f, tab).await {
        return add_msg(
            e.unwrap_or_else(|| "db error".into()),
            "danger".into(),
            "/account/login".into(),
        )
        .await;
    }
    Redirect::to(back).into_response()
}

/// Удаление комментария любой таблицы: права автора, удаление, редирект back.
pub(crate) async fn apply_del(
    i: &AuthRedis,
    t: &AuToken,
    tab: &str,
    key: Key<'_>,
    cid: &str,
    back: &str,
) -> Response {
    let cmt = match views::id_cmt_key(i.pool.clone(), &key, cid, tab).await {
        Ok(c) => c,
        Err(e) => {
            return add_msg(
                e.unwrap_or_else(|| "db error".into()),
                "danger".into(),
                back.into(),
            )
            .await;
        }
    };
    if !can_edit(t, cmt.user_id) {
        return add_msg("forbidden".into(), "danger".into(), back.into()).await;
    }
    if let Err(e) = cmt_del(i.pool.clone(), key, cid, tab).await {
        return add_msg(
            e.unwrap_or_else(|| "db error".into()),
            "danger".into(),
            "/account/login".into(),
        )
        .await;
    }
    Redirect::to(back).into_response()
}

pub async fn get_update_cmt(
    headers: HeaderMap,
    Path((tab, key, cid)): Path<(String, String, String)>,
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
    let k = match parse_key(tab, &key) {
        Ok(k) => k,
        Err(e) => return err_page(&templates, "update_cmt", e).into_response(),
    };
    show_update(&i, &t, tab, k, &cid, &templates).await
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
    Path((tab, key, cid)): Path<(String, String, String)>,
    State(i): State<Arc<AuthRedis>>,
) -> Response {
    let t = match auth_msg(&i, headers).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return add_msg("bad table".into(), "danger".into(), "/account/login".into()).await;
    };
    let k = match parse_key(tab, &key) {
        Ok(k) => k,
        Err(e) => return add_msg(e.into(), "danger".into(), "/account/login".into()).await,
    };
    let back = detail_url(tab, &key);
    apply_del(&i, &t, tab, k, &cid, &back).await
}

pub async fn post_update_cmt(
    headers: HeaderMap,
    Path((tab, key, cid)): Path<(String, String, String)>,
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
    let k = match parse_key(tab, &key) {
        Ok(k) => k,
        Err(e) => return add_msg(e.into(), "danger".into(), "/account/login".into()).await,
    };
    let back = detail_url(tab, &key);
    apply_update(&i, &t, tab, k, &cid, f, &back).await
}