use axum::{
    Extension,
    extract::{OriginalUri, Path, State},
    http::header::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
use chrono::NaiveDate;
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{
    auth::models::AuthRedis,
    comments::models::FormComment,
    comments::views::list_cmt,
    common::{Templates, parse_dt},
    provision::models::{Prd, Prh},
    provision::repository::{all_days, all_hours, details_prd, details_prh},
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
fn parse_d(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

pub async fn get_detail_days(
    headers: HeaderMap,
    Path(prv_id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return err_page(&templates, "detail_days", "unauthorized").into_response(),
    };
    let Ok(number) = prv_id.parse::<i32>() else {
        return err_page(&templates, "detail_days", "bad id").into_response();
    };
    let d = match details_prd(i.pool.clone(), number).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "detail_days", &e.unwrap_or_default()).into_response();
        }
    };
    // FIX (A5): len_cmt искал provision_d по username (такой колонки нет) -> всегда 0.
    // Считаем из списка комментариев, который и так загружается по id.
    let cmt = list_cmt(i.pool.clone(), number, "provision_d")
        .await
        .ok()
        .flatten();
    let n = cmt.as_ref().map(|c| c.comments.len()).unwrap_or(0) as i32;
    let mut ctx = Context::new();
    ctx.insert("len_cmt", &n);
    if let Some(c) = &cmt {
        ctx.insert("cmt", c);
    }
    ctx.insert("t", &t);
    ctx.insert("i", &d);
    render(&templates, "detail_days", &ctx).into_response()
}

pub async fn post_detail_days(
    headers: HeaderMap,
    Path(prv_id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    OriginalUri(original_uri): OriginalUri,
    axum_extra::extract::Form(f): axum_extra::extract::Form<Prd>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return err_page(&templates, "detail_days", "unauthorized").into_response(),
    };
    let Ok(number) = prv_id.parse::<i32>() else {
        return err_page(&templates, "detail_days", "bad id").into_response();
    };

    if f.title.is_some() {
        // FIX (A2): строки -> даты; пустые/невалидные значения дают понятную ошибку, а не 422
        let (Some(start), Some(end)) = (
            f.s_dates.as_deref().and_then(parse_d),
            f.e_dates.as_deref().and_then(parse_d),
        ) else {
            return err_page(
                &templates,
                "detail_days",
                "enter a valid period (start and end)",
            )
            .into_response();
        };
        if start > end {
            return err_page(&templates, "detail_days", "start must be <= end").into_response();
        }
        let mut pg = match i.pool.get().await {
            Ok(c) => c,
            Err(e) => return err_page(&templates, "detail_days", &e.to_string()).into_response(),
        };
        let tx = match pg.transaction().await {
            Ok(x) => x,
            Err(e) => return err_page(&templates, "detail_days", &e.to_string()).into_response(),
        };
        let lock = tx
            .query_opt(
                "SELECT id FROM provision_d WHERE id=$1 FOR UPDATE",
                &[&number],
            )
            .await;
        match lock {
            Ok(Some(_)) => {}
            Ok(None) => {
                return err_page(&templates, "detail_days", "provision not found").into_response();
            }
            Err(e) => return err_page(&templates, "detail_days", &e.to_string()).into_response(),
        }
        let ok: bool = match tx.query_one(
            "SELECT EXISTS(SELECT 1 FROM provision_d WHERE id=$1 AND completed=true AND st_date <= $2 AND en_date >= $3 AND NOT EXISTS (SELECT 1 FROM unnest(COALESCE(s_dates,'{}'::date[]), COALESCE(e_dates,'{}'::date[])) AS t(s,e) WHERE daterange(t.s,t.e,'[]') && daterange($2,$3,'[]')))",
            &[&number, &start, &end],
        ).await { Ok(r) => r.get(0), Err(e) => return err_page(&templates, "detail_days", &e.to_string()).into_response() };
        if !ok {
            return err_page(
                &templates,
                "detail_days",
                "the entered period does not match the date attachments",
            )
            .into_response();
        }
        if let Err(e) = tx.execute(
            "INSERT INTO booking (user_id, provision_d_id, title, description, st_date, en_date, created_at) VALUES ($1,$2,$3,$4,$5,$6,now())",
            &[&t.id, &number, &f.title.clone().unwrap_or_default(), &f.description, &start, &end],
        ).await { return err_page(&templates, "detail_days", &e.to_string()).into_response(); }
        let s_vec = vec![start];
        let e_vec = vec![end];
        let d_vec = vec![start, end];
        if let Err(e) = tx.execute(
            "UPDATE provision_d SET s_dates=ARRAY_CAT(COALESCE(s_dates,'{}'::date[]),$2), e_dates=ARRAY_CAT(COALESCE(e_dates,'{}'::date[]),$3), dates=ARRAY_CAT(COALESCE(dates,'{}'::date[]),$4), updated_at=now() WHERE id=$1",
            &[&number, &s_vec, &e_vec, &d_vec],
        ).await { return err_page(&templates, "detail_days", &e.to_string()).into_response(); }
        if let Err(e) = tx.commit().await {
            return err_page(&templates, "detail_days", &e.to_string()).into_response();
        }
        return Redirect::to("/booking/all-booking").into_response();
    }

    if f.comment.is_some() {
        // FIX: to_id берём из пути (авторитетно), а не из скрытого поля формы
        let pat = FormComment {
            to_id: Some(number),
            len_cmt: f.len_cmt,
            comment: f.comment,
        };
        if let Err(e) = pat
            .insert_cmt(i.pool.clone(), t.id, t.email, t.username, "provision_d")
            .await
        {
            return err_page(&templates, "detail_days", &e.unwrap_or_default()).into_response();
        }
    }
    Redirect::to(original_uri.path()).into_response()
}

pub async fn get_detail_hours(
    headers: HeaderMap,
    Path(prv_id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return err_page(&templates, "detail_hours", "unauthorized").into_response(),
    };
    let Ok(number) = prv_id.parse::<i32>() else {
        return err_page(&templates, "detail_hours", "bad id").into_response();
    };
    let d = match details_prh(i.pool.clone(), number).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "detail_hours", &e.unwrap_or_default()).into_response();
        }
    };
    // FIX (A5): аналогично detail_days
    let cmt = list_cmt(i.pool.clone(), number, "provision_h")
        .await
        .ok()
        .flatten();
    let n = cmt.as_ref().map(|c| c.comments.len()).unwrap_or(0) as i32;
    let mut ctx = Context::new();
    ctx.insert("len_cmt", &n);
    if let Some(c) = &cmt {
        ctx.insert("cmt", c);
    }
    ctx.insert("t", &t);
    ctx.insert("i", &d);
    render(&templates, "detail_hours", &ctx).into_response()
}

pub async fn post_detail_hours(
    headers: HeaderMap,
    Path(prv_id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    OriginalUri(original_uri): OriginalUri,
    axum_extra::extract::Form(f): axum_extra::extract::Form<Prh>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return err_page(&templates, "detail_hours", "unauthorized").into_response(),
    };
    let Ok(number) = prv_id.parse::<i32>() else {
        return err_page(&templates, "detail_hours", "bad id").into_response();
    };

    if f.title.is_some() {
        // FIX (A2): datetime-local без секунд больше не даёт 422
        let (Some(start), Some(end)) = (
            f.s_hours.as_deref().and_then(parse_dt),
            f.e_hours.as_deref().and_then(parse_dt),
        ) else {
            return err_page(
                &templates,
                "detail_hours",
                "enter a valid period (start and end)",
            )
            .into_response();
        };
        if start > end {
            return err_page(&templates, "detail_hours", "start must be <= end").into_response();
        }
        let mut pg = match i.pool.get().await {
            Ok(c) => c,
            Err(e) => return err_page(&templates, "detail_hours", &e.to_string()).into_response(),
        };
        let tx = match pg.transaction().await {
            Ok(x) => x,
            Err(e) => return err_page(&templates, "detail_hours", &e.to_string()).into_response(),
        };
        let lock = tx
            .query_opt(
                "SELECT id FROM provision_h WHERE id=$1 FOR UPDATE",
                &[&number],
            )
            .await;
        match lock {
            Ok(Some(_)) => {}
            Ok(None) => {
                return err_page(&templates, "detail_hours", "provision not found").into_response();
            }
            Err(e) => return err_page(&templates, "detail_hours", &e.to_string()).into_response(),
        }
        let ok: bool = match tx.query_one(
            "SELECT EXISTS(SELECT 1 FROM provision_h WHERE id=$1 AND completed=true AND st_hour <= $2 AND en_hour >= $3 AND NOT EXISTS (SELECT 1 FROM unnest(COALESCE(s_hours,'{}'::timestamp[]), COALESCE(e_hours,'{}'::timestamp[])) AS t(s,e) WHERE tsrange(t.s,t.e,'[]') && tsrange($2,$3,'[]')))",
            &[&number, &start, &end],
        ).await { Ok(r) => r.get(0), Err(e) => return err_page(&templates, "detail_hours", &e.to_string()).into_response() };
        if !ok {
            return err_page(
                &templates,
                "detail_hours",
                "the entered period does not match the hour attachments",
            )
            .into_response();
        }
        if let Err(e) = tx.execute(
            "INSERT INTO booking (user_id, provision_h_id, title, description, st_hour, en_hour, created_at) VALUES ($1,$2,$3,$4,$5,$6,now())",
            &[&t.id, &number, &f.title.clone().unwrap_or_default(), &f.description, &start, &end],
        ).await { return err_page(&templates, "detail_hours", &e.to_string()).into_response(); }
        let s_vec = vec![start];
        let e_vec = vec![end];
        let d_vec = vec![start, end];
        if let Err(e) = tx.execute(
            "UPDATE provision_h SET s_hours=ARRAY_CAT(COALESCE(s_hours,'{}'::timestamp[]),$2), e_hours=ARRAY_CAT(COALESCE(e_hours,'{}'::timestamp[]),$3), hours=ARRAY_CAT(COALESCE(hours,'{}'::timestamp[]),$4), updated_at=now() WHERE id=$1",
            &[&number, &s_vec, &e_vec, &d_vec],
        ).await { return err_page(&templates, "detail_hours", &e.to_string()).into_response(); }
        if let Err(e) = tx.commit().await {
            return err_page(&templates, "detail_hours", &e.to_string()).into_response();
        }
        return Redirect::to("/booking/all-booking").into_response();
    }

    if f.comment.is_some() {
        let pat = FormComment {
            to_id: Some(number),
            len_cmt: f.len_cmt,
            comment: f.comment,
        };
        if let Err(e) = pat
            .insert_cmt(i.pool.clone(), t.id, t.email, t.username, "provision_h")
            .await
        {
            return err_page(&templates, "detail_hours", &e.unwrap_or_default()).into_response();
        }
    }
    Redirect::to(original_uri.path()).into_response()
}

pub async fn get_all_days(
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let all = match all_days(i.pool.clone()).await {
        Ok(v) => v,
        Err(e) => return err_page(&templates, "all_days", &e.unwrap_or_default()).into_response(),
    };
    let mut c = Context::new();
    c.insert("all", &all);
    render(&templates, "all_days", &c).into_response()
}
pub async fn get_all_hours(
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let all = match all_hours(i.pool.clone()).await {
        Ok(v) => v,
        Err(e) => return err_page(&templates, "all_hours", &e.unwrap_or_default()).into_response(),
    };
    let mut c = Context::new();
    c.insert("all", &all);
    render(&templates, "all_hours", &c).into_response()
}
