use axum::{
    Extension,
    extract::{Form, Path, State},
    http::header::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{
    auth::models::AuthRedis,
    comments::views::{Key, list_cmt},
    common::Templates,
    schedule::models::{FormPlaces, FormSelect, Tickets},
    schedule::views::{all_rec, all_sch, details, details_sch, places_select, sch_select},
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

pub async fn get_all_sch(
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let all = match all_sch(i.pool.clone()).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "all_schedule", &e.unwrap_or_default()).into_response();
        }
    };
    let mut c = Context::new();
    c.insert("all", &all);
    render(&templates, "all_schedule", &c).into_response()
}

pub async fn get_all_recording(
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let all = match all_rec(i.pool.clone()).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "all_recording", &e.unwrap_or_default()).into_response();
        }
    };
    let mut c = Context::new();
    c.insert("all", &all);
    render(&templates, "all_recording", &c).into_response()
}

pub async fn get_select(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return err_page(&templates, "select_schedule", "unauthorized").into_response(),
    };
    let all = match sch_select(i.pool.clone()).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "select_schedule", &e.unwrap_or_default()).into_response();
        }
    };
    let mut c = Context::new();
    c.insert("all", &all);
    c.insert("t", &t);
    render(&templates, "select_schedule", &c).into_response()
}

pub async fn post_select(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    Form(f): Form<FormSelect>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return err_page(&templates, "select_schedule", "unauthorized").into_response(),
    };
    let mut pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return err_page(&templates, "select_schedule", &e.to_string()).into_response(),
    };
    let tx = match pg.transaction().await {
        Ok(x) => x,
        Err(e) => return err_page(&templates, "select_schedule", &e.to_string()).into_response(),
    };
    let row = match tx
        .query_opt(
            "SELECT hours, occupied FROM schedule WHERE id=$1 FOR UPDATE",
            &[&f.to_schedule],
        )
        .await
    {
        Ok(r) => r,
        Err(e) => return err_page(&templates, "select_schedule", &e.to_string()).into_response(),
    };
    let Some(row) = row else {
        return err_page(&templates, "select_schedule", "schedule not found").into_response();
    };
    let hours: Option<Vec<chrono::NaiveDateTime>> = row.get(0);
    let occ: Option<Vec<chrono::NaiveDateTime>> = row.get(1);
    if !hours.unwrap_or_default().contains(&f.record_h) {
        return err_page(&templates, "select_schedule", "hour is not in schedule").into_response();
    }
    if occ.unwrap_or_default().contains(&f.record_h) {
        return err_page(
            &templates,
            "select_schedule",
            "this hour is already occupied",
        )
        .into_response();
    }
    let record_d = f.record_h.date();
    if let Err(e) = tx.execute(
        "INSERT INTO recording (user_id, to_schedule, record_d, record_h, created_at) VALUES ($1,$2,$3,$4,now())",
        &[&t.id, &f.to_schedule, &record_d, &f.record_h],
    ).await {
        return err_page(&templates, "select_schedule", &e.to_string()).into_response();
    }
    let occupied = vec![f.record_h];
    if let Err(e) = tx.execute(
        "UPDATE schedule SET occupied=ARRAY_CAT(COALESCE(occupied,'{}'::timestamp[]),$2), updated_at=now() WHERE id=$1",
        &[&f.to_schedule, &occupied],
    ).await {
        return err_page(&templates, "select_schedule", &e.to_string()).into_response();
    }
    if let Err(e) = tx.commit().await {
        return err_page(&templates, "select_schedule", &e.to_string()).into_response();
    }
    Redirect::to("/schedule/all-sch").into_response()
}

pub async fn get_detail(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return Redirect::to("/account/login").into_response(),
        Err(Some(e)) => return err_page(&templates, "detail_schedule", &e).into_response(),
    };
    let Ok(number) = id.parse::<i32>() else {
        return err_page(&templates, "detail_schedule", "bad id").into_response();
    };
    let d = match details_sch(i.pool.clone(), number).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "detail_schedule", &e.unwrap_or_default()).into_response();
        }
    };

    // Единый блок комментариев (comments JSONB): новый API (pool, tab, key).
    let cmt = list_cmt(i.pool.clone(), "schedule", Key::Id(number))
        .await
        .unwrap_or_default();

    let mut c = Context::new();
    c.insert("t", &t);
    c.insert("i", &d);
    c.insert("tab", &"schedule");
    c.insert("key", &number.to_string());
    c.insert("number", &number);
    c.insert("len_cmt", &cmt.len());
    c.insert("cmt", &cmt);
    render(&templates, "detail_schedule", &c).into_response()
}

pub async fn get_places(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return err_page(&templates, "places_schedule", "unauthorized").into_response(),
    };
    let all = match places_select(i.pool.clone()).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "places_schedule", &e.unwrap_or_default()).into_response();
        }
    };
    let mut c = Context::new();
    c.insert("t", &t);
    c.insert("all", &all);
    render(&templates, "places_schedule", &c).into_response()
}

pub async fn post_places(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    axum_extra::extract::Form(f): axum_extra::extract::Form<FormPlaces>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return err_page(&templates, "places_schedule", "unauthorized").into_response(),
    };
    let e: Vec<i32> = f
        .on_off
        .iter()
        .zip(f.places.iter())
        .filter(|(c, _)| c.parse::<i32>().unwrap_or(0) == 1)
        .map(|(_, d)| *d)
        .collect();
    let title = match details(i.pool.clone(), f.to_schedule).await {
        Ok(v) => v,
        Err(er) => {
            return err_page(&templates, "places_schedule", &er.unwrap_or_default())
                .into_response();
        }
    };

    let tickets = serde_json::to_value(Tickets {
        to_schedule: f.to_schedule,
        title,
        record_h: f.record_h,
        places: e.clone(),
    })
    .unwrap_or_default();

    let mut pg = match i.pool.get().await {
        Ok(c) => c,
        Err(er) => return err_page(&templates, "places_schedule", &er.to_string()).into_response(),
    };
    let tx = match pg.transaction().await {
        Ok(x) => x,
        Err(er) => return err_page(&templates, "places_schedule", &er.to_string()).into_response(),
    };
    let row = match tx
        .query_opt(
            "SELECT non_places, hours, places FROM schedule WHERE id=$1 FOR UPDATE",
            &[&f.to_schedule],
        )
        .await
    {
        Ok(r) => r,
        Err(er) => return err_page(&templates, "places_schedule", &er.to_string()).into_response(),
    };

    let Some(row) = row else {
        return err_page(&templates, "places_schedule", "schedule not found").into_response();
    };
    let busy: Option<Vec<i32>> = row.get(0);
    let busy = busy.unwrap_or_default();
    let hours: Option<Vec<chrono::NaiveDateTime>> = row.get(1);
    let places: Option<Vec<i32>> = row.get(2);
    let places = places.unwrap_or_default();
    if !hours.unwrap_or_default().contains(&f.record_h) {
        return err_page(&templates, "places_schedule", "hour is not in schedule").into_response();
    }
    if e.is_empty() || e.iter().any(|p| !places.contains(p)) {
        return err_page(&templates, "places_schedule", "choose available places").into_response();
    }
    if e.iter().any(|p| busy.contains(p)) {
        return err_page(
            &templates,
            "places_schedule",
            "some places are already occupied",
        )
        .into_response();
    }
    if let Err(er) = tx.execute("INSERT INTO recording (user_id, to_schedule, record_h, places, tickets, created_at) VALUES ($1,$2,$3,$4,$5,now())", &[&t.id, &f.to_schedule, &f.record_h, &e, &tickets]).await {
            return err_page(&templates, "places_schedule", &er.to_string()).into_response();
        }

    if let Err(er) = tx.execute("UPDATE schedule SET non_places=ARRAY_CAT(COALESCE(non_places,'{}'::int[]),$2), completed=$3, updated_at=now() WHERE id=$1", &[&f.to_schedule, &e, &false]).await {
            return err_page(&templates, "places_schedule", &er.to_string()).into_response();
        }

    if let Err(er) = tx.commit().await {
        return err_page(&templates, "places_schedule", &er.to_string()).into_response();
    }
    Redirect::to("/schedule/all-recording").into_response()
}
