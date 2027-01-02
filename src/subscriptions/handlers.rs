use axum::{
    Extension,
    extract::{Form, State},
    response::{IntoResponse, Redirect, Response},
};
use rand::distr::{Alphanumeric, SampleString};
use std::sync::Arc;

use crate::{
    auth::models::AuthRedis,
    common::Templates,
    ctx::{Page, err_page, render},
    subscriptions::models::{FormResolution, FormSsc},
    subscriptions::repository::{all_groups, ssc_owner, ssc_to_user},
    subscriptions::views::{insert_ssc_group, resolution_group, resolution_user},
};

// локальные fn render / fn err_page удалены — они в crate::ctx
// HeaderMap, Html, Tera, Context больше не нужны

pub async fn get_owner_ssc(
    mut page: Page,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    // поведение как раньше: гость видит страницу с "unauthorized".
    // нужен редирект на логин — let t = match page.user() { Ok(t) => t, Err(r) => return r };
    let Some(t) = page.t().cloned() else {
        return err_page(&templates, "ssc_owner", &page, "unauthorized").into_response();
    };
    let all = match ssc_owner(i.pool.clone(), t.id).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "ssc_owner", &page, &e.unwrap_or_default())
                .into_response();
        }
    };
    page.set("all", &all);
    render(&templates, "ssc_owner", &page).into_response()
}

pub async fn get_to_user(
    mut page: Page,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let Some(t) = page.t().cloned() else {
        return err_page(&templates, "ssc_to_user", &page, "unauthorized").into_response();
    };
    let all = match ssc_to_user(i.pool.clone(), t.id).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "ssc_to_user", &page, &e.unwrap_or_default())
                .into_response();
        }
    };
    page.set("all", &all);
    render(&templates, "ssc_to_user", &page).into_response()
}

pub async fn get_groups(
    mut page: Page,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    if page.t().is_none() {
        return err_page(&templates, "groups_subscriptions", &page, "unauthorized").into_response();
    }
    let all = match all_groups(i.pool.clone()).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(
                &templates,
                "groups_subscriptions",
                &page,
                &e.unwrap_or_default(),
            )
            .into_response();
        }
    };
    page.set("all", &all); // "cls" в groups.html нигде не используется — убран
    render(&templates, "groups_subscriptions", &page).into_response()
}

// FIX: добавлены авторизация и проверка, что подписка адресована текущему пользователю
pub async fn post_resolution_user(
    page: Page, // ДО Form
    State(i): State<Arc<AuthRedis>>,
    Form(form): Form<FormResolution>,
) -> Response {
    let t = match page.user() {
        Ok(t) => t,
        Err(r) => return r, // Redirect на /account/login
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

pub async fn post_ssc_group(
    page: Page,
    State(i): State<Arc<AuthRedis>>,
    Form(form): Form<FormSsc>,
) -> Response {
    let t = match page.user() {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(to_group) = form.to_group else {
        return Redirect::to("/subscriptions/groups").into_response();
    }; // FIX: без unwrap
    let _ = insert_ssc_group(i.pool.clone(), t.id, "ssc group", "expr", to_group, t).await;
    Redirect::to("/subscriptions/groups").into_response()
}

// FIX: авторизация + владелец группы; dialogue генерируется (TEXT)
pub async fn post_resolution_group(
    page: Page,
    State(i): State<Arc<AuthRedis>>,
    Form(form): Form<FormResolution>,
) -> Response {
    let t = match page.user() {
        Ok(t) => t,
        Err(r) => return r,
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
