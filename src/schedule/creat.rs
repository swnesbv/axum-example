use axum::{
    Extension,
    extract::State,
    http::header::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
use chrono::NaiveDateTime;
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{auth::models::AuthRedis, common::Templates, schedule::models::FormSch};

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
fn parse(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").ok()
}

pub async fn get_creat(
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
    render(&templates, "creat_schedule", &c).into_response()
}

pub async fn post_creat(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    axum_extra::extract::Form(f): axum_extra::extract::Form<FormSch>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let fail = |msg: &str| err_page(&templates, "creat_schedule", msg).into_response();
    let start = match f.st_hour.as_deref() {
        Some(s) if !s.is_empty() => match parse(s) {
            Some(d) => Some(d),
            None => return fail("bad start"),
        },
        _ => None,
    };
    let end = match f.en_hour.as_deref() {
        Some(s) if !s.is_empty() => match parse(s) {
            Some(d) => Some(d),
            None => return fail("bad end"),
        },
        _ => None,
    };
    if matches!((start, end), (Some(s), Some(e)) if s > e) {
        return fail("start must be <= end");
    }

    let hours: Option<Vec<NaiveDateTime>> = f
        .list
        .map(|list| {
            list.iter()
                .filter(|s| !s.trim().is_empty())
                .filter_map(|s| parse(s))
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty());

    // FIX (A6): места приходят строками; пустые inputs пропускаем,
    // невалидное непустое значение — понятная ошибка вместо 422.
    let mut places_vec: Vec<i32> = Vec::new();
    if let Some(list) = &f.places {
        for s in list.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
            match s.parse::<i32>() {
                Ok(v) => places_vec.push(v),
                Err(_) => return fail("bad places value"),
            }
        }
    }
    let places: Option<Vec<i32>> = Some(places_vec).filter(|v| !v.is_empty());
    if let Some(p) = &places
        && p.iter().any(|x| !(1..=10).contains(x))
    {
        return fail("places must be within 1..=10");
    }

    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string()),
    };
    if let Err(e) = pg.execute(
        "INSERT INTO schedule (user_id, title, description, st_hour, en_hour, hours, places, created_at) VALUES ($1,$2,$3,$4,$5,$6,$7,now())",
        &[&t.id, &f.title, &f.description, &start, &end, &hours, &places],
    ).await { return fail(&e.to_string()); }
    Redirect::to("/schedule/all-sch").into_response()
}
