use std::sync::Arc;
use axum::{
    extract::{Form, State},
    response::{Html, IntoResponse, Redirect},
    http::{header::{HeaderMap}},
    Extension,
};
use tera::Context;

use crate::{
    common::{Templates},
    auth::models::{AuthRedis},
    schedule::models::{FormPlaces, FormSelect, Tickets},
    schedule::views::{all_rec, all_sch, details, places_select, sch_select},
};

pub async fn get_all_sch(
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>
) -> impl IntoResponse {

    let all = all_sch(i.pool.clone()).await.unwrap();

    let mut context = Context::new();
    context.insert("all", &all);
    Html(templates.render("all_schedule", &context).unwrap())
}

pub async fn get_all_recording(
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>
) -> impl IntoResponse {

    let all = all_rec(i.pool.clone()).await.unwrap();

    let mut context = Context::new();
    context.insert("all", &all);
    Html(templates.render("all_recording", &context).unwrap())
}

pub async fn get_select(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>
) -> Result<impl IntoResponse, impl IntoResponse> {

    let mut context = Context::new();

    let t = match i.ctx(headers).await {
        Ok(Some(expr)) => expr,
        Err(Some(err)) => {
            context.insert("err", &err);
            return Err(Html(templates.render("detail_days", &context).unwrap()))
        }
        Ok(None) | Err(None) => {
            context.insert("err", "Caramba bullfighting and damn it");
            return Err(Html(templates.render("select_schedule", &context).unwrap()))
        }
    };

    let a = sch_select(i.pool.clone()).await;
    let _ = match a {
        Ok(expr) => {
            context.insert("all", &expr);
            Ok(Html(templates.render("select_schedule", &context).unwrap()))
        }
        Err(Some(err)) => {
            context.insert("err", &err.to_string());
            Err(Html(templates.render("select_schedule", &context).unwrap()))
        }
        Err(None) => {
            context.insert("is_no", "Caramba bullfighting and damn it");
            Err(Html(templates.render("select_schedule", &context).unwrap()))
        }
    };

    context.insert("t", &t);
    Ok(Html(templates.render("select_schedule", &context).unwrap()))
}

pub async fn post_select(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    Form(f): Form<FormSelect>,
) -> impl IntoResponse {

    let mut context = Context::new();
    let t = match i.ctx(headers).await {
        Ok(Some(expr)) => expr,
        Err(Some(err)) => {
            context.insert("err", &err);
            return Err(Html(templates.render("select_schedule", &context).unwrap()))
        }
        Ok(None) | Err(None) => {
            context.insert("err", "Caramba bullfighting and damn it");
            return Err(Html(templates.render("select_schedule", &context).unwrap()))
        }
    };

    let pg = match i.pool.get().await{
        Ok(expr) => expr,
        Err(err) => {
            context.insert("err", &err.to_string());
            return Err(Html(templates.render("select_schedule", &context).unwrap()))
        }
    };

    let insert = pg.query(
        "INSERT INTO recording (user_id, to_schedule, record_d, record_h, created_at) VALUES ($1,$2,$3,$4,now())",
        &[&t.id, &f.to_schedule, &f.record_d, &f.record_h]
        ).await;
    let _ = match insert {
        Ok(expr) => Ok(expr),
        Err(err) => Err(err.to_string()),
    };

    let occupied = vec![f.record_h];
    let update = pg.query(
        "UPDATE schedule SET occupied=ARRAY_CAT(occupied, $2), completed=$3, updated_at=now() WHERE id=$1",
        &[&f.to_schedule, &occupied, &false]
    ).await;

    let _ = match update {
        Ok(expr) => Ok(expr),
        Err(err) => Err(err.to_string()),
    };
    Ok(Redirect::to("/schedule/all-sch").into_response())
}

pub async fn get_places(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Result<impl IntoResponse, impl IntoResponse> {

    let mut context = Context::new();

    let t = match i.ctx(headers).await {
        Ok(Some(expr)) => expr,
        Err(Some(err)) => {
            context.insert("err", &err);
            return Err(Html(templates.render("places_schedule", &context).unwrap()))
        }
        Ok(None) | Err(None) => {
            context.insert("err", "Caramba bullfighting and damn it");
            return Err(Html(templates.render("places_schedule", &context).unwrap()))
        }
    };

    let all = places_select(i.pool.clone()).await;
    let _ = match all {
        Ok(expr) => {
            context.insert("all", &expr);
            Ok(Html(templates.render("places", &context).unwrap()))
        }
        Err(Some(err)) => {
            context.insert("err", &err.to_string());
            Err(Html(templates.render("places_schedule", &context).unwrap()))
        }
        Err(None) => {
            context.insert("is_no", "Caramba bullfighting and damn it");
            Err(Html(templates.render("places_schedule", &context).unwrap()))
        }
    };

    context.insert("t", &t);
    Ok(Html(templates.render("places_schedule", &context).unwrap()))
}

pub async fn post_places(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    axum_extra::extract::Form(f): axum_extra::extract::Form<FormPlaces>,
) -> impl IntoResponse {

    let mut context = Context::new();

    let t = match i.ctx(headers).await {
        Ok(Some(expr)) => expr,
        Err(Some(err)) => {

            context.insert("err", &err);
            return Err(Html(templates.render("places_schedule", &context).unwrap()))
        }
        Ok(None) | Err(None) => {
            context.insert("err", "Caramba bullfighting and damn it");
            return Err(Html(templates.render("places_schedule", &context).unwrap()))
        }
    };

    let mut v: Vec<i32> = vec![];
    let mut e = vec![];

    for i in f.on_off {
        let g = i.parse::<i32>().unwrap();
        v.push(g);
    }
    for (c, d) in v.iter().zip(f.places.iter()) {
        if *c == 1 {
            e.push(*d);
        }
    }

    let details = details(i.pool.clone(), f.to_schedule).await;
    let sch: Tickets = Tickets::default();
    let _ = match details {
        Ok(expr) => {
            let _: Tickets = Tickets {
                to_schedule: f.to_schedule,
                title:       expr,
                record_h:    f.record_h,
                places:      f.places
            };
            Ok(Html(templates.render("places_schedule", &context).unwrap()))
        }
        Err(Some(err)) => {
            context.insert("err", &err.to_string());
            Err(Html(templates.render("places_schedule", &context).unwrap()))
        }
        Err(None) => {
            context.insert("is_no", "Caramba bullfighting and damn it");
            Err(Html(templates.render("places_schedule", &context).unwrap()))
        }
    };

    let str_t = serde_json::to_string(&sch).unwrap();
    let tickets: serde_json::Value = serde_json::from_str(&str_t).unwrap();

    let pg = match i.pool.get().await{
        Ok(expr) => expr,
        Err(err) => {
            let mut context = Context::new();
            context.insert("err", &err.to_string());
            return Err(Html(templates.render("places_schedule", &context).unwrap()))
        }
    };

    let insert = pg.query(
        "INSERT INTO recording (user_id, to_schedule, record_h, places, tickets, created_at) VALUES ($1,$2,$3,$4,$5,now())",
        &[&t.id, &f.to_schedule, &f.record_h, &e, &tickets]
    ).await;
    let _ = match insert {
        Ok(expr) => Ok(expr),
        Err(err) => Err(err.to_string()),
    };

    let update = pg.query(
        "UPDATE schedule SET non_places=ARRAY_CAT(non_places, $2), completed=$3, updated_at=$4 WHERE id=$1",
        &[&f.to_schedule, &e, &false]
    ).await;

    let _ = match update {
        Ok(expr) => Ok(expr),
        Err(err) => Err(err.to_string()),
    };
    Ok(Redirect::to("/schedule/all-recording").into_response())
}
