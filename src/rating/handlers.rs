//! JSON-эндпоинты рейтинга. Гость читает агрегаты, голосует только авторизованный.
//! Auth — через Page (ровно один in_check на запрос), 401 JSON вместо редиректа.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;
use std::sync::Arc;

use crate::{
    auth::models::AuthRedis,
    ctx::Page,
    rating::{
        models::{BatchQuery, VoteForm, valid_key, valid_tab},
        repository,
    },
};

fn bad(msg: &str) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "err": msg }))).into_response()
}
fn srv(e: String) -> Response {
    (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "err": e }))).into_response()
}
fn unauth() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "err": "login required" })),
    )
        .into_response()
}

/// GET /rating/{tab}/{key}
pub async fn get_one(
    State(i): State<Arc<AuthRedis>>,
    Path((tab, key)): Path<(String, String)>,
    page: Page,
) -> Response {
    if !valid_tab(&tab) || !valid_key(&key) {
        return bad("bad tab/key");
    }
    let uid = page.t().map(|t| t.id);
    match repository::agg(i.pool.clone(), &tab, &key, uid).await {
        Ok(a) => Json(a).into_response(),
        Err(e) => srv(e),
    }
}

/// POST /rating/{tab}/{key}  {"value": 1..5}
pub async fn post_vote(
    State(i): State<Arc<AuthRedis>>,
    Path((tab, key)): Path<(String, String)>,
    page: Page,
    Json(f): Json<VoteForm>,
) -> Response {
    if !valid_tab(&tab) || !valid_key(&key) {
        return bad("bad tab/key");
    }
    if !(1..=5).contains(&f.value) {
        return bad("value must be 1..=5");
    }
    let Some(t) = page.t().cloned() else {
        return unauth();
    };
    if let Err(e) = repository::vote(i.pool.clone(), &tab, &key, t.id, f.value).await {
        return srv(e);
    }
    match repository::agg(i.pool.clone(), &tab, &key, Some(t.id)).await {
        Ok(a) => Json(a).into_response(),
        Err(e) => srv(e),
    }
}

/// DELETE /rating/{tab}/{key} — отозвать свою оценку.
pub async fn delete_vote(
    State(i): State<Arc<AuthRedis>>,
    Path((tab, key)): Path<(String, String)>,
    page: Page,
) -> Response {
    if !valid_tab(&tab) || !valid_key(&key) {
        return bad("bad tab/key");
    }
    let Some(t) = page.t().cloned() else {
        return unauth();
    };
    if let Err(e) = repository::unvote(i.pool.clone(), &tab, &key, t.id).await {
        return srv(e);
    }
    match repository::agg(i.pool.clone(), &tab, &key, Some(t.id)).await {
        Ok(a) => Json(a).into_response(),
        Err(e) => srv(e),
    }
}

/// GET /rating/{tab}?keys=1,2,3 — один запрос на страницу-список.
pub async fn get_batch(
    State(i): State<Arc<AuthRedis>>,
    Path(tab): Path<String>,
    Query(q): Query<BatchQuery>,
    page: Page,
) -> Response {
    if !valid_tab(&tab) {
        return bad("bad tab");
    }
    let keys: Vec<String> = q
        .keys
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| valid_key(s))
        .collect();
    if keys.is_empty() || keys.len() > 200 {
        return bad("keys: 1..=200");
    }
    let uid = page.t().map(|t| t.id);
    match repository::batch(i.pool.clone(), &tab, &keys, uid).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => srv(e),
    }
}
