use axum::{
    Extension,
    extract::{Path, State},
    http::header::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{
    auth::models::AuthRedis,
    comments::views::{i_comments, len_cmt},
    common::Templates,
    profile::views::{all, details},
    subscriptions::repository::check_ssc,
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

pub async fn index(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let mut ctx = Context::new();
    match i.ctx(headers).await {
        Ok(t) => {
            ctx.insert("t", &t);
        }
        Err(Some(e)) => {
            ctx.insert("err", &e);
        }
        Err(None) => {
            ctx.insert("is_no", "auth backend unavailable");
        }
    }
    render(&templates, "index", &ctx).into_response()
}

pub async fn users(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let mut ctx = Context::new();
    let visit = match i.ctx(headers).await {
        Ok(v) => v,
        Err(Some(e)) => return err_page(&templates, "users_account", &e).into_response(),
        Err(None) => None,
    };
    ctx.insert("visit", &visit);
    let ssc = check_ssc(i.pool.clone()).await.unwrap_or_default();
    ctx.insert("ssc", &ssc);
    let all_users = match all(i.pool.clone()).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "users_account", &e.unwrap_or_default()).into_response();
        }
    };
    ctx.insert("all_users", &all_users);
    render(&templates, "users_account", &ctx).into_response()
}

pub async fn user(
    headers: HeaderMap,
    Path(name): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return Redirect::to("/account/login").into_response(),
        Err(Some(e)) => return err_page(&templates, "user_account", &e).into_response(),
    };
    let user = match details(i.pool.clone(), name.clone()).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "user_account", &e.unwrap_or_default()).into_response();
        }
    };
    let n = len_cmt(i.pool.clone(), &name, "users").await.unwrap_or(0);
    let cmt = i_comments(i.pool.clone(), &name, "users")
        .await
        .unwrap_or(None);
    let mut ctx = Context::new();
    ctx.insert("t", &t);
    ctx.insert("name", &name);
    ctx.insert("len_cmt", &n);
    ctx.insert("i", &user);
    ctx.insert("cmt", &cmt);
    render(&templates, "user_account", &ctx).into_response()
}
