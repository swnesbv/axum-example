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
    subscriptions::models::{FormResolution, FormSsc},
    subscriptions::repository::{all_groups, ssc_owner, ssc_to_user},
    subscriptions::views::{insert_ssc_group, resolution_group, resolution_user},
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

pub async fn get_owner_ssc(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return err_page(&templates, "ssc_owner", "unauthorized").into_response(),
    };
    let all = match ssc_owner(i.pool.clone(), t.id).await {
        Ok(v) => v,
        Err(e) => return err_page(&templates, "ssc_owner", &e.unwrap_or_default()).into_response(),
    };
    let mut c = Context::new();
    c.insert("all", &all);
    render(&templates, "ssc_owner", &c).into_response()
}
pub async fn get_to_user(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return err_page(&templates, "ssc_to_user", "unauthorized").into_response(),
    };
    let all = match ssc_to_user(i.pool.clone(), t.id).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "ssc_to_user", &e.unwrap_or_default()).into_response();
        }
    };
    let mut c = Context::new();
    c.insert("all", &all);
    render(&templates, "ssc_to_user", &c).into_response()
}

// FIX: добавлены авторизация и проверка, что подписка адресована текущему пользователю
pub async fn post_resolution_user(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Form(form): Form<FormResolution>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(_) => return Redirect::to("/account/login").into_response(),
    };
    let row = match pg
        .query_opt("SELECT to_user FROM subscriptions WHERE id=$1", &[&form.id])
        .await
    {
        Ok(r) => r,
        Err(_) => return Redirect::to("/subscriptions/ssc-to-user").into_response(),
    };
    let to_user: Option<i32> = row.and_then(|r| r.get(0));
    if to_user != Some(t.id) {
        return Redirect::to("/account/login").into_response();
    }
    let dialogue = Alphanumeric.sample_string(&mut rand::rng(), 16);
    let _ = resolution_user(i.pool.clone(), form.id, dialogue.clone()).await;
    Redirect::to(&format!("/chat-room/room/{dialogue}")).into_response()
}

pub async fn get_groups(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return err_page(&templates, "groups_subscriptions", "unauthorized").into_response(),
    };
    let all = match all_groups(i.pool.clone()).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "groups_subscriptions", &e.unwrap_or_default())
                .into_response();
        }
    };
    let mut c = Context::new();
    c.insert("cls", &t);
    c.insert("all", &all);
    render(&templates, "groups_subscriptions", &c).into_response()
}

pub async fn post_ssc_group(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Form(form): Form<FormSsc>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Some(to_group) = form.to_group else {
        return Redirect::to("/subscriptions/groups").into_response();
    }; // FIX: без unwrap
    let _ = insert_ssc_group(i.pool.clone(), t.id, "ssc group", "expr", to_group, t).await;
    Redirect::to("/subscriptions/groups").into_response()
}

// FIX: авторизация + владелец группы; dialogue генерируется (TEXT)
pub async fn post_resolution_group(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Form(form): Form<FormResolution>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Some(to_group) = form.to_group else {
        return Redirect::to("/subscriptions/groups").into_response();
    };
    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(_) => return Redirect::to("/subscriptions/groups").into_response(),
    };
    let owner: Option<i32> = match pg
        .query_opt("SELECT user_id FROM groups WHERE id=$1", &[&to_group])
        .await
    {
        Ok(Some(r)) => r.get(0),
        _ => None,
    };
    if owner != Some(t.id) {
        return Redirect::to("/account/login").into_response();
    }
    let dialogue = Alphanumeric.sample_string(&mut rand::rng(), 16);
    let _ = resolution_group(i.pool.clone(), form.id, dialogue).await;
    Redirect::to("/subscriptions/groups").into_response()
}
