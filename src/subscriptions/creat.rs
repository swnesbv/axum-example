use axum::{
    Extension,
    extract::{Form, State},
    http::header::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
use rand::distr::{Alphanumeric, SampleString};
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{
    auth::models::AuthRedis,
    common::Templates,
    photo::repository::add_msg,
    subscriptions::models::{FormGroup, FormSsc},
    subscriptions::views::{insert_ssc_group, insert_ssc_user},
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
fn uniq_title(prefix: &str, a: i32, b: i32) -> String {
    format!(
        "{prefix}-{a}-{b}-{}",
        Alphanumeric.sample_string(&mut rand::rng(), 8)
    )
}

pub async fn post_ssc_user(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Form(form): Form<FormSsc>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Some(to_user) = form.to_user else {
        return Redirect::to("/account/users").into_response();
    };
    if to_user == t.id {
        return add_msg(
            "нельзя подписаться на себя".into(),
            "danger".into(),
            "/account/users".into(),
        )
        .await;
    }
    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return add_msg(e.to_string(), "danger".into(), "/account/users".into()).await,
    };
    match pg
        .query_opt("SELECT 1 FROM users WHERE id=$1", &[&to_user])
        .await
    {
        Ok(Some(_)) => {}
        _ => {
            return add_msg(
                "пользователь не найден".into(),
                "danger".into(),
                "/account/users".into(),
            )
            .await;
        }
    }
    // FIX: не плодим дубли — уникальность (user_id, to_user) в схеме не задана
    match pg
        .query_opt(
            "SELECT 1 FROM subscriptions WHERE user_id=$1 AND to_user=$2",
            &[&t.id, &to_user],
        )
        .await
    {
        Ok(Some(_)) => {
            return add_msg(
                "вы уже подписаны на этого пользователя".into(),
                "info".into(),
                "/account/users".into(),
            )
            .await;
        }
        Ok(None) => {}
        Err(e) => return add_msg(e.to_string(), "danger".into(), "/account/users".into()).await,
    }
    drop(pg);

    let title = uniq_title("ssc-user", t.id, to_user);
    if let Err(e) = insert_ssc_user(
        i.pool.clone(),
        t.id,
        &title,
        "description ssc user",
        to_user,
        t,
    )
    .await
    {
        return add_msg(
            e.unwrap_or_else(|| "db error".into()),
            "danger".into(),
            "/account/users".into(),
        )
        .await;
    }
    // успех — возвращаемся на список пользователей с flash-сообщением
    add_msg(
        "подписка оформлена".into(),
        "success".into(),
        "/account/users".into(),
    )
    .await
}

pub async fn get_creat_group(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let mut c = Context::new();
    c.insert("t", &t);
    render(&templates, "creat_subscriptions", &c).into_response()
}

pub async fn post_creat_group(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    Form(form): Form<FormGroup>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    if form.title.trim().is_empty() {
        return err_page(&templates, "creat_subscriptions", "bad title").into_response();
    }
    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => {
            return err_page(&templates, "creat_subscriptions", &e.to_string()).into_response();
        }
    };
    if let Err(e) = pg
        .execute(
            "INSERT INTO groups (user_id, title, description, created_at) VALUES ($1,$2,$3,now())",
            &[&t.id, &form.title, &form.description],
        )
        .await
    {
        return err_page(&templates, "creat_subscriptions", &e.to_string()).into_response();
    }
    Redirect::to("/subscriptions/groups").into_response()
}

pub async fn post_ssc_group(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Form(form): Form<FormSsc>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Some(to_group) = form.to_group else {
        return Redirect::to("/subscriptions/groups").into_response();
    };
    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => {
            return add_msg(
                e.to_string(),
                "danger".into(),
                "/subscriptions/groups".into(),
            )
            .await;
        }
    };
    match pg
        .query_opt("SELECT 1 FROM groups WHERE id=$1", &[&to_group])
        .await
    {
        Ok(Some(_)) => {}
        _ => {
            return add_msg(
                "группа не найдена".into(),
                "danger".into(),
                "/subscriptions/groups".into(),
            )
            .await;
        }
    }
    drop(pg);
    let title = uniq_title("ssc-group", t.id, to_group);
    if let Err(e) = insert_ssc_group(i.pool.clone(), t.id, &title, "expr", to_group, t).await {
        return add_msg(
            e.unwrap_or_else(|| "db error".into()),
            "danger".into(),
            "/subscriptions/groups".into(),
        )
        .await;
    }
    Redirect::to("/subscriptions/groups").into_response()
}
