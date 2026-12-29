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
    comments::views_id::id_cmt,
    common::Templates,
    photo::repository::add_msg,
};

fn render(t: &Tera, name: &str, ctx: &Context) -> Html<String> {
    Html(
        t.render(name, ctx)
            .unwrap_or_else(|e| format!("template error: {e}")),
    )
}
fn err_page(t: &Tera, name: &str, msg: &str) -> Html<String> {
    let mut c = Context::new();
    c.insert("err", msg);
    render(t, name, &c)
}
/// Редактировать/удалять может автор комментария или admin.
fn can_edit(t: &AuToken, name: &str) -> bool {
    t.username == name || t.status.iter().any(|s| s == "admin")
}

pub async fn get_update_id_cmt(
    headers: HeaderMap,
    Path((name_id, cid)): Path<(i32, String)>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return Redirect::to("/account/login").into_response(),
        Err(Some(e)) => return err_page(&templates, "update_cmt", &e).into_response(),
    };
    if !can_edit(&t, &t.username) {
        return err_page(&templates, "update_cmt", "forbidden").into_response();
    }
    let cmt = match id_cmt(i.pool.clone(), &name_id, &cid, "products").await {
        Ok(c) => c,
        Err(e) => {
            return err_page(&templates, "update_cmt", &e.unwrap_or_default()).into_response();
        }
    };
    let mut ctx = Context::new();
    ctx.insert("t", &t);
    ctx.insert("i", &cmt);
    render(&templates, "update_cmt", &ctx).into_response()
}

pub async fn get_cmt_del(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return Redirect::to("/account/login").into_response(),
        Err(Some(e)) => return err_page(&templates, "cmt_del", &e).into_response(),
    };
    let mut ctx = Context::new();
    ctx.insert("t", &t);
    render(&templates, "cmt_del", &ctx).into_response()
}

pub async fn post_cmt_del(
    headers: HeaderMap,
    Path((name_id, cid)): Path<(String, String)>,
    State(i): State<Arc<AuthRedis>>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    if !can_edit(&t, &t.username) {
        return add_msg(
            "forbidden".into(),
            "danger".into(),
            format!("/products/detail/{name_id}"),
        )
        .await;
    }
    if let Err(e) = cmt_del(i.pool.clone(), &name_id, &cid, "products").await {
        return add_msg(
            e.unwrap_or_else(|| "db error".into()),
            "danger".into(),
            "/account/login".into(),
        )
        .await;
    }
    Redirect::to(&format!("/products/detail/{name_id}")).into_response()
}

pub async fn post_update_cmt(
    headers: HeaderMap,
    Path((name_id, cid)): Path<(String, String)>,
    State(i): State<Arc<AuthRedis>>,
    Form(f): Form<FormUpdateCmt>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    if !can_edit(&t, &t.username) {
        return add_msg(
            "forbidden".into(),
            "danger".into(),
            format!("/products/detail/{name_id}"),
        )
        .await;
    }
    if let Err(e) = replace_cms(i.pool.clone(), &name_id, &cid, f, "products").await {
        return add_msg(
            e.unwrap_or_else(|| "db error".into()),
            "danger".into(),
            "/account/login".into(),
        )
        .await;
    }
    Redirect::to(&format!("/products/detail/{name_id}")).into_response()
}
