use std::sync::Arc;
use axum::{
    extract::{State},
    response::{Html, IntoResponse, Redirect},
    http::{header::{HeaderMap}},
    Extension,
};
use chrono::{NaiveDateTime};
use tera::Context;

use crate::{
    common::Templates,
    auth::models::{AuthRedis},
    schedule::models::FormSch,
    // util::r_body::InputBody
};

pub async fn get_creat(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> impl IntoResponse {

    let mut context = Context::new();

    let t = match i.ctx(headers).await {
        Ok(Some(expr)) => expr,
        Err(Some(err)) => {
            context.insert("err", &err.to_string());
            return Ok(Html(templates.render("creat_schedule", &context).unwrap()));
        }
        Ok(None) | Err(None) => return Err(Redirect::to("/account/login").into_response()),
    };

    context.insert("t", &t);
    Ok(Html(templates.render("creat_schedule", &context).unwrap()))
}

#[axum::debug_handler()]
pub async fn post_creat(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    axum_extra::extract::Form(f): axum_extra::extract::Form<FormSch>,
) -> impl IntoResponse {

    let t = match i.ctx(headers).await {
        Ok(Some(expr)) => expr,
        Err(Some(err)) => {
            let mut context = Context::new();
            context.insert("err", &err.to_string());
            return Err(Html(templates.render("creat_schedule", &context).unwrap()));
        }
        Ok(None) | Err(None) => return Ok(Redirect::to("/account/login").into_response()),
    };



    let start: Option<NaiveDateTime> = f.st_hour.map(|expr| NaiveDateTime::parse_from_str(&expr, "%Y-%m-%dT%H:%M").unwrap());
    let end: Option<NaiveDateTime> = f.en_hour.map(|expr| NaiveDateTime::parse_from_str(&expr, "%Y-%m-%dT%H:%M").unwrap());

    let mut hours: Option<Vec<NaiveDateTime>> = Some(Vec::new());
    hours = match f.list {
        Some(expr) => {
            for i in expr {
                if !i.is_empty() {
                    hours.as_mut().expect("REASON").push(NaiveDateTime::parse_from_str(&i, "%Y-%m-%dT%H:%M").unwrap())
                }
            }
            None
        }
        None => None
    };

    let pg = match i.pool.get().await{
        Ok(expr) => expr,
        Err(err) => {
            let mut context = Context::new();
            context.insert("err", &err.to_string());
            return Err(Html(templates.render("creat_schedule", &context).unwrap()));
        }
    };
    let result = pg.execute(
        "INSERT INTO schedule (user_id, title, description, st_hour, en_hour, hours, created_at) VALUES ($1,$2,$3,$4,$5,$6,now())",
         &[&t.id, &f.title, &f.description, &start, &end, &hours]
    ).await;
    match result {
        Ok(result) => result,
        Err(err) => {
            let mut context = Context::new();
            context.insert("err_token", &err.to_string());
            return Err(Html(templates.render("creat_schedule", &context).unwrap()));
        }
    };
    Ok(Redirect::to("/schedule/all-sch").into_response())
}

