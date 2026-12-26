use axum::{
    Extension,
    extract::State,
    http::header::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
use chrono::NaiveDate;
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{
    auth::models::AuthRedis,
    booking::dates::{check_prd_end, check_prd_list, check_prd_start},
    booking::hours::{check_prh_end, check_prh_list, check_prh_start},
    booking::models::{CheckListPrD, CheckListPrH},
    booking::repository::all,
    common::{Templates, parse_dt, to_token},
};

fn render(t: &Tera, name: &str, ctx: &Context) -> Html<String> {
    Html(
        t.render(name, ctx)
            .unwrap_or_else(|e| format!("template error: {e}")),
    )
}
fn err_page(t: &Tera, name: &str, msg: &str) -> Response {
    let mut c = Context::new();
    c.insert("err", msg);
    render(t, name, &c).into_response()
}

pub async fn get_matching_days(Extension(templates): Extension<Templates>) -> impl IntoResponse {
    render(&templates, "matching_days", &Context::new())
}
pub async fn get_matching_hours(Extension(templates): Extension<Templates>) -> impl IntoResponse {
    render(&templates, "matching_hours", &Context::new())
}

pub async fn get_search_days(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let token = match to_token(headers, "period".to_string()) {
        Ok(Some(expr)) => expr,
        Ok(None) | Err(None) => return Redirect::to("/booking/matching-days").into_response(),
        Err(Some(err)) => return err_page(&templates, "search_days", &err),
    };
    // FIX (A4): позиции важны! Cookie "period=start,end"; при пустом start
    // (",end") прежний filter(!is_empty) сдвигал end в start.
    let mut parts = token.splitn(2, ',');
    let a = parts
        .next()
        .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok());
    let b = parts
        .next()
        .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok());
    let v: Vec<NaiveDate> = a.into_iter().chain(b).collect();

    let res = match (a.is_some(), b.is_some()) {
        (true, true) => check_prd_list(i.pool.clone(), a, b).await,
        (true, false) => check_prd_start(i.pool.clone(), a).await,
        (false, true) => check_prd_end(i.pool.clone(), b).await,
        _ => Ok(Some(vec![CheckListPrD::default()])),
    };
    let pr_list = match res {
        Ok(Some(expr)) => expr,
        Ok(None) => vec![CheckListPrD::default()],
        Err(Some(err)) => return err_page(&templates, "search_days", &err),
        Err(None) => return err_page(&templates, "search_days", "no data"),
    };
    let mut ctx = Context::new();
    ctx.insert("v", &v);
    ctx.insert("start", &a);
    ctx.insert("end", &b);
    ctx.insert("pr_list", &pr_list);
    render(&templates, "search_days", &ctx).into_response()
}

pub async fn get_search_hours(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let token = match to_token(headers, "period".to_string()) {
        Ok(Some(expr)) => expr,
        Ok(None) | Err(None) => return Redirect::to("/booking/matching-hours").into_response(),
        Err(Some(err)) => return err_page(&templates, "search_hours", &err),
    };

    let mut parts = token.splitn(2, ',');
    let a = parts.next().and_then(parse_dt);
    let b = parts.next().and_then(parse_dt);
    let v: Vec<chrono::NaiveDateTime> = a.into_iter().chain(b).collect();

    let res = match (a.is_some(), b.is_some()) {
        (true, true) => check_prh_list(i.pool.clone(), a, b).await,
        (true, false) => check_prh_start(i.pool.clone(), a).await,
        (false, true) => check_prh_end(i.pool.clone(), b).await,
        _ => Ok(Some(vec![CheckListPrH::default()])),
    };
    let pr_list = match res {
        Ok(Some(expr)) => expr,
        Ok(None) => vec![CheckListPrH::default()],
        Err(Some(err)) => return err_page(&templates, "search_hours", &err),
        Err(None) => return err_page(&templates, "search_hours", "no data"),
    };
    let mut ctx = Context::new();
    ctx.insert("v", &v);
    ctx.insert("start", &a);
    ctx.insert("end", &b);
    ctx.insert("pr_list", &pr_list);
    render(&templates, "search_hours", &ctx).into_response()
}

pub async fn bkg_all(
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let bkg = match all(i.pool.clone()).await {
        Ok(v) => v,
        Err(Some(e)) => return err_page(&templates, "all_booking", &e),
        Err(None) => vec![],
    };
    let mut ctx = Context::new();
    ctx.insert("bkg", &bkg);
    render(&templates, "all_booking", &ctx).into_response()
}
