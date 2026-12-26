use axum::{
    Extension,
    body::Body,
    extract::State,
    http::header::HeaderMap,
    http::{Response, StatusCode},
    response::{Html, IntoResponse, Redirect},
};
use chrono::{NaiveDate, Utc};
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{
    auth::models::AuthRedis,
    booking::models::FormSearchPrd,
    common::{Templates, parse_dt},
    provision::models::{FormCreatBkgD, FormCreatBkgH},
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
fn period_redirect(location: &str, start: &str, end: &str) -> Response<Body> {
    let token = format!("{start},{end}");
    Response::builder()
        .status(StatusCode::FOUND)
        .header("Location", location)
        .header(
            "Set-Cookie",
            format!("period={token}; Path=/; HttpOnly; SameSite=Lax"),
        )
        .body(Body::empty())
        .unwrap()
}
fn parse_d(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

// FIX (A2): axum_extra::extract::Form (serde_html_form): пустое поле -> None,
// время парсится строкой (datetime-local шлёт без секунд).
pub async fn post_matching_days(
    Extension(templates): Extension<Templates>,
    axum_extra::extract::Form(f): axum_extra::extract::Form<FormSearchPrd>,
) -> impl IntoResponse {
    let start = f.start.as_deref().and_then(parse_d);
    let end = f.end.as_deref().and_then(parse_d);
    let today = Utc::now().date_naive();
    if start.map(|d| d < today).unwrap_or(false)
        || end.map(|d| d < today).unwrap_or(false)
        || matches!((start, end), (Some(s), Some(e)) if s > e)
    {
        return Err(err_page(
            &templates,
            "matching_days",
            "Please enter proper dates..!",
        ));
    }
    Ok(period_redirect(
        "/booking/search-days",
        f.start.as_deref().unwrap_or(""),
        f.end.as_deref().unwrap_or(""),
    ))
}

pub async fn post_matching_hours(
    Extension(templates): Extension<Templates>,
    axum_extra::extract::Form(f): axum_extra::extract::Form<FormSearchPrd>,
) -> impl IntoResponse {
    let start = f.start.as_deref().and_then(parse_dt);
    let end = f.end.as_deref().and_then(parse_dt);
    let now = Utc::now().naive_utc();
    if start.map(|d| d < now).unwrap_or(false)
        || end.map(|d| d < now).unwrap_or(false)
        || matches!((start, end), (Some(s), Some(e)) if s > e)
    {
        return Err(err_page(
            &templates,
            "matching_hours",
            "Please enter proper hours..!",
        ));
    }
    Ok(period_redirect(
        "/booking/search-hours",
        f.start.as_deref().unwrap_or(""),
        f.end.as_deref().unwrap_or(""),
    ))
}

pub async fn post_search_days(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    axum_extra::extract::Form(f): axum_extra::extract::Form<FormCreatBkgD>,
) -> impl IntoResponse {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return Err(err_page(&templates, "search_days", "unauthorized")),
        Err(Some(e)) => return Err(err_page(&templates, "search_days", &e)),
    };
    let Ok(number) = f.prv_id.parse::<i32>() else {
        return Err(err_page(&templates, "search_days", "bad id"));
    };
    // FIX (A2): даты приходит строкой из <input type="date">
    let (Some(start), Some(end)) = (parse_d(&f.s_dates), parse_d(&f.e_dates)) else {
        return Err(err_page(
            &templates,
            "search_days",
            "enter a valid period (start and end)",
        ));
    };
    if start > end {
        return Err(err_page(&templates, "search_days", "start must be <= end"));
    }

    let mut pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return Err(err_page(&templates, "search_days", &e.to_string())),
    };
    let tx = match pg.transaction().await {
        Ok(x) => x,
        Err(e) => return Err(err_page(&templates, "search_days", &e.to_string())),
    };
    // 1) блокировка строки ДО проверки — иначе гонка двойной брони
    let lock = tx
        .query_opt(
            "SELECT id FROM provision_d WHERE id=$1 FOR UPDATE",
            &[&number],
        )
        .await;
    match lock {
        Ok(Some(_)) => {}
        Ok(None) => return Err(err_page(&templates, "search_days", "provision not found")),
        Err(e) => return Err(err_page(&templates, "search_days", &e.to_string())),
    }
    // 2) проверка пересечения по всем интервалам
    let ok: bool = match tx.query_one(
        "SELECT EXISTS(SELECT 1 FROM provision_d WHERE id=$1 AND completed=true AND st_date <= $2 AND en_date >= $3 AND NOT EXISTS (SELECT 1 FROM unnest(COALESCE(s_dates,'{}'::date[]), COALESCE(e_dates,'{}'::date[])) AS t(s,e) WHERE daterange(t.s,t.e,'[]') && daterange($2,$3,'[]')))",
        &[&number, &start, &end],
    ).await { Ok(r) => r.get(0), Err(e) => return Err(err_page(&templates, "search_days", &e.to_string())) };
    if !ok {
        return Err(err_page(
            &templates,
            "search_days",
            "the entered period does not match the date attachments",
        ));
    }

    if let Err(e) = tx.execute(
        "INSERT INTO booking (user_id, provision_d_id, title, description, st_date, en_date, created_at) VALUES ($1,$2,$3,$4,$5,$6,now())",
        &[&t.id, &number, &f.title, &f.description, &start, &end],
    ).await { return Err(err_page(&templates, "search_days", &e.to_string())); }

    let s_vec = vec![start];
    let e_vec = vec![end];
    let d_vec = vec![start, end];
    if let Err(e) = tx.execute(
        "UPDATE provision_d SET s_dates=ARRAY_CAT(COALESCE(s_dates,'{}'::date[]),$2), e_dates=ARRAY_CAT(COALESCE(e_dates,'{}'::date[]),$3), dates=ARRAY_CAT(COALESCE(dates,'{}'::date[]),$4), updated_at=now() WHERE id=$1",
        &[&number, &s_vec, &e_vec, &d_vec],
    ).await { return Err(err_page(&templates, "search_days", &e.to_string())); }
    if let Err(e) = tx.commit().await {
        return Err(err_page(&templates, "search_days", &e.to_string()));
    }
    Ok(Redirect::to("/booking/all-booking").into_response())
}

pub async fn post_search_hours(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    axum_extra::extract::Form(f): axum_extra::extract::Form<FormCreatBkgH>,
) -> impl IntoResponse {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return Err(err_page(&templates, "search_hours", "unauthorized")),
        Err(Some(e)) => return Err(err_page(&templates, "search_hours", &e)),
    };
    let Ok(number) = f.prv_id.parse::<i32>() else {
        return Err(err_page(&templates, "search_hours", "bad id"));
    };
    // FIX (A2): datetime-local без секунд больше не даёт 422
    let (Some(start), Some(end)) = (parse_dt(&f.s_hours), parse_dt(&f.e_hours)) else {
        return Err(err_page(
            &templates,
            "search_hours",
            "enter a valid period (start and end)",
        ));
    };
    if start > end {
        return Err(err_page(&templates, "search_hours", "start must be <= end"));
    }

    let mut pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return Err(err_page(&templates, "search_hours", &e.to_string())),
    };
    let tx = match pg.transaction().await {
        Ok(x) => x,
        Err(e) => return Err(err_page(&templates, "search_hours", &e.to_string())),
    };
    let lock = tx
        .query_opt(
            "SELECT id FROM provision_h WHERE id=$1 FOR UPDATE",
            &[&number],
        )
        .await;
    match lock {
        Ok(Some(_)) => {}
        Ok(None) => return Err(err_page(&templates, "search_hours", "provision not found")),
        Err(e) => return Err(err_page(&templates, "search_hours", &e.to_string())),
    }
    let ok: bool = match tx.query_one(
        "SELECT EXISTS(SELECT 1 FROM provision_h WHERE id=$1 AND completed=true AND st_hour <= $2 AND en_hour >= $3 AND NOT EXISTS (SELECT 1 FROM unnest(COALESCE(s_hours,'{}'::timestamp[]), COALESCE(e_hours,'{}'::timestamp[])) AS t(s,e) WHERE tsrange(t.s,t.e,'[]') && tsrange($2,$3,'[]')))",
        &[&number, &start, &end],
    ).await { Ok(r) => r.get(0), Err(e) => return Err(err_page(&templates, "search_hours", &e.to_string())) };
    if !ok {
        return Err(err_page(
            &templates,
            "search_hours",
            "the entered period does not match the hour attachments",
        ));
    }

    if let Err(e) = tx.execute(
        "INSERT INTO booking (user_id, provision_h_id, title, description, st_hour, en_hour, created_at) VALUES ($1,$2,$3,$4,$5,$6,now())",
        &[&t.id, &number, &f.title, &f.description, &start, &end],
    ).await { return Err(err_page(&templates, "search_hours", &e.to_string())); }
    let s_vec = vec![start];
    let e_vec = vec![end];
    let d_vec = vec![start, end];
    if let Err(e) = tx.execute(
        "UPDATE provision_h SET s_hours=ARRAY_CAT(COALESCE(s_hours,'{}'::timestamp[]),$2), e_hours=ARRAY_CAT(COALESCE(e_hours,'{}'::timestamp[]),$3), hours=ARRAY_CAT(COALESCE(hours,'{}'::timestamp[]),$4), updated_at=now() WHERE id=$1",
        &[&number, &s_vec, &e_vec, &d_vec],
    ).await { return Err(err_page(&templates, "search_hours", &e.to_string())); }
    if let Err(e) = tx.commit().await {
        return Err(err_page(&templates, "search_hours", &e.to_string()));
    }
    Ok(Redirect::to("/booking/all-booking").into_response())
}
