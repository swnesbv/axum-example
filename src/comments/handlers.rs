//! Единые HTTP-обработчики комментариев для ВСЕХ таблиц (хранилище comments JSONB).
//! {tab} — таблица (views::tab_name), {key} — username или числовой id записи,
//! {cid} — id комментария. Одинаковые помощники для всех шести сценариев.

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
    comments::models::{Cmt, FormCmt, FormCmtUpdate},
    comments::repository,
    comments::views::{self, Key, parse_key, tab_name},
    common::Templates,
    photo::repository::add_msg,
};

/// Имена шаблонов (регистрируются в distribution/routes_comments.rs).
const LIST: &str = "cmt";
const UPD: &str = "update_cmt";
const DEL: &str = "cmt_del";

/// Рендер шаблона; ошибка шаблона — текстом, без паники.
fn render(t: &Tera, name: &str, ctx: &Context) -> Html<String> {
    Html(
        t.render(name, ctx)
            .unwrap_or_else(|e| format!("template error: {e}")),
    )
}

/// Страница с сообщением об ошибке.
fn err_page(t: &Tera, name: &str, msg: &str) -> Html<String> {
    let mut c = Context::new();
    c.insert("err", msg);
    render(t, name, &c)
}

/// Редактировать/удалять может автор комментария или admin.
fn can_edit(t: &AuToken, author_id: i32) -> bool {
    t.id == author_id || t.status.iter().any(|s| s == "admin")
}

/// Адрес страницы записи для редиректа после любого POST.
/// Для таблиц без детальной страницы — их список.
fn detail_url(tab: &str, key: &str) -> String {
    match tab {
        "users" if key.parse::<i32>().is_ok() => "/account/users".to_string(),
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

/// Авторизация для GET-страниц: ошибка — на той же странице.
async fn auth_page(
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
async fn auth_msg(i: &AuthRedis, headers: HeaderMap) -> Result<AuToken, Response> {
    match i.ctx(headers).await {
        Ok(Some(t)) => Ok(t),
        Ok(None) | Err(None) => Err(Redirect::to("/account/login").into_response()),
        Err(Some(e)) => Err(add_msg(e, "danger".into(), "/account/login".into()).await),
    }
}

/// Разбор {tab}/{key} для GET: ошибка — страница ошибки.
fn get_target<'a>(
    templates: &Tera,
    tpl: &str,
    seg: &'a str,
    key: &'a str,
) -> Result<(&'static str, Key<'a>), Response> {
    let Some(tab) = tab_name(seg) else {
        return Err(err_page(templates, tpl, "bad table").into_response());
    };
    match parse_key(tab, key) {
        Ok(k) => Ok((tab, k)),
        Err(e) => Err(err_page(templates, tpl, e).into_response()),
    }
}

/// Разбор {tab}/{key} для POST: ошибка — flash-сообщение.
async fn post_target<'a>(seg: &'a str, key: &'a str) -> Result<(&'static str, Key<'a>), Response> {
    let Some(tab) = tab_name(seg) else {
        return Err(add_msg("bad table".into(), "danger".into(), "/account/login".into()).await);
    };
    match parse_key(tab, key) {
        Ok(k) => Ok((tab, k)),
        Err(e) => Err(add_msg(e.into(), "danger".into(), "/account/login".into()).await),
    }
}

/// Загрузить комментарий и проверить права (автор или admin) — для правки/удаления.
async fn edit_cmt(
    i: &AuthRedis,
    t: &AuToken,
    tab: &str,
    key: Key<'_>,
    cid: &str,
) -> Result<Cmt, String> {
    let c = views::id_cmt(i.pool.clone(), tab, key, cid)
        .await
        .map_err(|e| e.unwrap_or_else(|| "db error".into()))?;
    if !can_edit(t, c.user_id) {
        return Err("forbidden".into());
    }
    Ok(c)
}

/// GET /cmt/{tab}/{key} — список комментариев записи + форма создания.
pub async fn get_cmt(
    headers: HeaderMap,
    Path((seg, key)): Path<(String, String)>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match auth_page(&i, headers, &templates, LIST).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let (tab, k) = match get_target(&templates, LIST, &seg, &key) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let cmt = match views::list_cmt(i.pool.clone(), tab, k).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, LIST, &e.unwrap_or_else(|| "db error".into()))
                .into_response();
        }
    };
    let mut ctx = Context::new();
    ctx.insert("t", &t);
    ctx.insert("tab", tab);
    ctx.insert("key", &key);
    ctx.insert("len_cmt", &cmt.len());
    ctx.insert("cmt", &cmt);
    render(&templates, LIST, &ctx).into_response()
}

/// POST /cmt/{tab}/{key} — создание комментария (единая точка для всех страниц).
pub async fn post_cmt(
    headers: HeaderMap,
    Path((seg, key)): Path<(String, String)>,
    State(i): State<Arc<AuthRedis>>,
    Form(f): Form<FormCmt>,
) -> Response {
    let t = match auth_msg(&i, headers).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let (tab, k) = match post_target(&seg, &key).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let back = detail_url(tab, &key);
    if let Err(e) = repository::insert_cmt(i.pool.clone(), tab, k, t.id, t.email, f).await {
        return add_msg(
            e.unwrap_or_else(|| "db error".into()),
            "danger".into(),
            back,
        )
        .await;
    }
    Redirect::to(&back).into_response()
}

/// GET /cmt/{tab}/{key}/{cid}/update — страница правки.
pub async fn get_update_cmt(
    headers: HeaderMap,
    Path((seg, key, cid)): Path<(String, String, String)>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match auth_page(&i, headers, &templates, UPD).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let (tab, k) = match get_target(&templates, UPD, &seg, &key) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let cmt = match edit_cmt(&i, &t, tab, k, &cid).await {
        Ok(c) => c,
        Err(e) => return err_page(&templates, UPD, &e).into_response(),
    };
    let mut ctx = Context::new();
    ctx.insert("t", &t);
    ctx.insert("i", &cmt);
    ctx.insert("tab", tab);
    ctx.insert("key", &key);
    ctx.insert("cid", &cid);
    render(&templates, UPD, &ctx).into_response()
}

/// POST /cmt/{tab}/{key}/{cid}/update — правка комментария.
pub async fn post_update_cmt(
    headers: HeaderMap,
    Path((seg, key, cid)): Path<(String, String, String)>,
    State(i): State<Arc<AuthRedis>>,
    Form(f): Form<FormCmtUpdate>,
) -> Response {
    let t = match auth_msg(&i, headers).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let (tab, k) = match post_target(&seg, &key).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let back = detail_url(tab, &key);
    if let Err(e) = edit_cmt(&i, &t, tab, k, &cid).await {
        return add_msg(e, "danger".into(), back).await;
    }
    if let Err(e) = repository::update_cmt(i.pool.clone(), tab, k, &cid, f).await {
        return add_msg(
            e.unwrap_or_else(|| "db error".into()),
            "danger".into(),
            back,
        )
        .await;
    }
    Redirect::to(&back).into_response()
}

/// GET /cmt/{tab}/{key}/{cid}/del — страница подтверждения удаления.
pub async fn get_del_cmt(
    headers: HeaderMap,
    Path((seg, key, cid)): Path<(String, String, String)>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match auth_page(&i, headers, &templates, DEL).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let (tab, k) = match get_target(&templates, DEL, &seg, &key) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let cmt = match edit_cmt(&i, &t, tab, k, &cid).await {
        Ok(c) => c,
        Err(e) => return err_page(&templates, DEL, &e).into_response(),
    };
    let mut ctx = Context::new();
    ctx.insert("t", &t);
    ctx.insert("i", &cmt);
    ctx.insert("tab", tab);
    ctx.insert("key", &key);
    ctx.insert("cid", &cid);
    render(&templates, DEL, &ctx).into_response()
}

/// POST /cmt/{tab}/{key}/{cid}/del — «мягкое» удаление комментария.
pub async fn post_del_cmt(
    headers: HeaderMap,
    Path((seg, key, cid)): Path<(String, String, String)>,
    State(i): State<Arc<AuthRedis>>,
) -> Response {
    let t = match auth_msg(&i, headers).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let (tab, k) = match post_target(&seg, &key).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let back = detail_url(tab, &key);
    if let Err(e) = edit_cmt(&i, &t, tab, k, &cid).await {
        return add_msg(e, "danger".into(), back).await;
    }
    if let Err(e) = repository::del_cmt(i.pool.clone(), tab, k, &cid).await {
        return add_msg(
            e.unwrap_or_else(|| "db error".into()),
            "danger".into(),
            back,
        )
        .await;
    }
    Redirect::to(&back).into_response()
}
