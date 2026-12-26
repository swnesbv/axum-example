use axum::{
    Extension,
    extract::{Form, Path, State},
    http::header::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
use chrono::{NaiveDate, NaiveDateTime, Utc};
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{
    auth::models::AuthRedis,
    common::{Templates, to_bool},
    provision::dates::{del_prd, one_update_prd, post_update_prd},
    provision::hours::{del_prh, one_update_prh, post_update_prh},
    provision::models::{FormPrH, FormStringPrd, UpPrD, UpPrH},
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

pub async fn get_creat_days(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let mut c = Context::new();
    c.insert("t", &t);
    render(&templates, "creat_days", &c).into_response()
}

pub async fn post_creat_days(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    Form(f): Form<FormStringPrd>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let start = f
        .st_date
        .as_deref()
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
    let end = f
        .en_date
        .as_deref()
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
    let today = Utc::now().date_naive();
    if start.map(|d| d < today).unwrap_or(true)
        || end.map(|d| d < today).unwrap_or(true)
        || matches!((start, end), (Some(s), Some(e)) if s > e)
    {
        return err_page(&templates, "creat_days", "Please enter proper dates..!").into_response();
    }
    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return err_page(&templates, "creat_days", &e.to_string()).into_response(),
    };
    if let Err(e) = pg.execute(
        "INSERT INTO provision_d (user_id, title, description, st_date, en_date, created_at) VALUES ($1,$2,$3,$4,$5,now())",
        &[&t.id, &f.title, &f.description, &start, &end],
    ).await { return err_page(&templates, "creat_days", &e.to_string()).into_response(); }
    Redirect::to("/provision/all-days").into_response()
}

pub async fn get_update_days(
    headers: HeaderMap,
    Path(prv_id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Ok(number) = prv_id.parse::<i32>() else {
        return err_page(&templates, "update_dates", "bad id").into_response();
    };
    let one = match one_update_prd(i.pool.clone(), number, t.id).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "update_dates", &e.unwrap_or_default()).into_response();
        }
    };
    let mut c = Context::new();
    c.insert("t", &t);
    c.insert("i", &one);
    render(&templates, "update_dates", &c).into_response()
}

pub async fn post_update_days(
    headers: HeaderMap,
    Path(prv_id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    Form(f): Form<FormStringPrd>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Ok(number) = prv_id.parse::<i32>() else {
        return err_page(&templates, "update_dates", "bad id").into_response();
    };
    // FIX: без unwrap/expect; владение проверяется в one_update_prd
    let one = match one_update_prd(i.pool.clone(), number, t.id).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "update_dates", &e.unwrap_or_default()).into_response();
        }
    };
    let start = match f.st_date.as_deref() {
        Some(s) if !s.is_empty() => match NaiveDate::parse_from_str(s, "%Y-%m-%d") {
            Ok(d) => Some(d),
            Err(_) => {
                return err_page(&templates, "update_dates", "bad start date").into_response();
            }
        },
        _ => one.st_date,
    };
    let end = match f.en_date.as_deref() {
        Some(s) if !s.is_empty() => match NaiveDate::parse_from_str(s, "%Y-%m-%d") {
            Ok(d) => Some(d),
            Err(_) => return err_page(&templates, "update_dates", "bad end date").into_response(),
        },
        _ => one.en_date,
    };
    let cpt = to_bool(f.completed.as_deref().unwrap_or("false")).unwrap_or(false); // FIX: было is_some()
    let p = UpPrD {
        title: f.title.clone(),
        description: f.description.clone(),
        st_date: start,
        en_date: end,
        completed: cpt,
    };
    if let Err(e) = post_update_prd(i.pool.clone(), p, number, t.id).await {
        return err_page(&templates, "update_dates", &e.unwrap_or_default()).into_response();
    }
    Redirect::to(&format!("/provision/detail-days/{prv_id}")).into_response()
}

pub async fn get_del_days(
    headers: HeaderMap,
    Path(prv_id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Ok(number) = prv_id.parse::<i32>() else {
        return Redirect::to("/provision/all-days").into_response();
    };
    let _ = del_prd(i.pool.clone(), number, t.id).await;
    Redirect::to("/provision/all-days").into_response()
}

pub async fn get_creat_hours(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let mut c = Context::new();
    c.insert("t", &t);
    render(&templates, "creat_hours", &c).into_response()
}

pub async fn post_creat_hours(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    Form(f): Form<FormPrH>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    // FIX: unwrap_or("") вместо "default string" (гарантированная паника)
    let start = match f.st_hour.as_deref() {
        Some(s) if !s.is_empty() => match NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M") {
            Ok(d) => Some(d),
            Err(_) => return err_page(&templates, "creat_hours", "bad start hour").into_response(),
        },
        _ => None,
    };
    let end = match f.en_hour.as_deref() {
        Some(s) if !s.is_empty() => match NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M") {
            Ok(d) => Some(d),
            Err(_) => return err_page(&templates, "creat_hours", "bad end hour").into_response(),
        },
        _ => None,
    };
    let now = Utc::now().naive_utc();
    if start.map(|d| d < now).unwrap_or(true)
        || end.map(|d| d < now).unwrap_or(true)
        || matches!((start, end), (Some(s), Some(e)) if s > e)
    {
        return err_page(&templates, "creat_hours", "Please enter proper hours..!").into_response(); // FIX: был шаблон creat_days
    }
    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return err_page(&templates, "creat_hours", &e.to_string()).into_response(),
    };
    if let Err(e) = pg.execute(
        "INSERT INTO provision_h (user_id, title, description, st_hour, en_hour, created_at) VALUES ($1,$2,$3,$4,$5,now())",
        &[&t.id, &f.title, &f.description, &start, &end],
    ).await { return err_page(&templates, "creat_hours", &e.to_string()).into_response(); }
    Redirect::to("/provision/all-hours").into_response()
}

pub async fn get_update_hours(
    headers: HeaderMap,
    Path(prv_id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Ok(number) = prv_id.parse::<i32>() else {
        return err_page(&templates, "update_hours", "bad id").into_response();
    };
    let one = match one_update_prh(i.pool.clone(), number, t.id).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "update_hours", &e.unwrap_or_default()).into_response();
        }
    };
    let mut c = Context::new();
    c.insert("t", &t);
    c.insert("i", &one);
    render(&templates, "update_hours", &c).into_response()
}

pub async fn post_update_hours(
    headers: HeaderMap,
    Path(prv_id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    Form(f): Form<FormPrH>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Ok(number) = prv_id.parse::<i32>() else {
        return err_page(&templates, "update_hours", "bad id").into_response();
    };
    let one = match one_update_prh(i.pool.clone(), number, t.id).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "update_hours", &e.unwrap_or_default()).into_response();
        }
    };
    let start = match f.st_hour.as_deref() {
        Some(s) if !s.is_empty() => match NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M") {
            Ok(d) => Some(d),
            Err(_) => {
                return err_page(&templates, "update_hours", "bad start hour").into_response();
            }
        },
        _ => one.st_hour,
    };
    let end = match f.en_hour.as_deref() {
        Some(s) if !s.is_empty() => match NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M") {
            Ok(d) => Some(d),
            Err(_) => return err_page(&templates, "update_hours", "bad end hour").into_response(),
        },
        _ => one.en_hour,
    };
    let cpt = to_bool(f.completed.as_deref().unwrap_or("false")).unwrap_or(false); // FIX
    let p = UpPrH {
        title: f.title.clone(),
        description: f.description.clone(),
        st_hour: start,
        en_hour: end,
        completed: cpt,
    };
    if let Err(e) = post_update_prh(i.pool.clone(), p, number, t.id).await {
        return err_page(&templates, "update_hours", &e.unwrap_or_default()).into_response();
    }
    Redirect::to(&format!("/provision/detail-hours/{prv_id}")).into_response()
}

pub async fn get_del_hours(
    headers: HeaderMap,
    Path(prv_id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Ok(number) = prv_id.parse::<i32>() else {
        return Redirect::to("/provision/all-hours").into_response();
    };
    let _ = del_prh(i.pool.clone(), number, t.id).await;
    Redirect::to("/provision/all-hours").into_response()
}
