use axum::{
    Extension,
    extract::State,
    http::header::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{
    auth::models::AuthRedis,
    common::Templates,
    products::models::{AmountPrice, FormProducts},
};

fn render(t: &Tera, name: &str, ctx: &Context) -> Html<String> {
    Html(
        t.render(name, ctx)
            .unwrap_or_else(|e| format!("template error: {e}")),
    )
}
fn err_page(t: &Tera, msg: &str) -> Html<String> {
    let mut c = Context::new();
    c.insert("err", msg);
    render(t, "creat_products", &c)
}
fn ok_range(v: Option<i32>) -> bool {
    v.map(|x| (1..=100).contains(&x)).unwrap_or(true)
}
fn cts_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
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
    render(&templates, "creat_products", &c).into_response()
}

pub async fn post_creat(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    axum_extra::extract::Form(f): axum_extra::extract::Form<FormProducts>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let fail = |msg: &str| err_page(&templates, msg).into_response();

    if f.title.trim().is_empty() || f.title.len() > 255 {
        return fail("bad title");
    }
    if ![
        f.a_container,
        f.a_boxes,
        f.a_carton,
        f.a_units,
        f.p_container,
        f.p_boxes,
        f.p_carton,
        f.p_units,
    ]
    .iter()
    .all(|v| ok_range(*v))
    {
        return fail("amount/price must be within 1..=100");
    }
    // cts попадают в URL без кодирования — разрешаем только безопасные символы
    let cts: Vec<String> = f
        .cts
        .clone()
        .unwrap_or_default()
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .collect();
    if cts.iter().any(|s| !cts_ok(s)) {
        return fail("cts: only letters, digits, '_' and '-' (max 32)");
    }

    let e: Vec<String> = f
        .on_off
        .iter()
        .zip(f.categories.iter())
        .filter(|(c, _)| c.as_str() == "1")
        .map(|(_, d)| d.clone())
        .collect();

    let amount = serde_json::to_value(AmountPrice {
        container: f.a_container,
        boxes: f.a_boxes,
        carton: f.a_carton,
        units: f.a_units,
    })
    .unwrap_or_default();
    let price = serde_json::to_value(AmountPrice {
        container: f.p_container,
        boxes: f.p_boxes,
        carton: f.p_carton,
        units: f.p_units,
    })
    .unwrap_or_default();

    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string()),
    };
    if let Err(err) = pg.execute(
        "INSERT INTO products (user_id, title, description, categories, cts, amount, price, created_at) VALUES ($1,$2,$3,$4,$5,$6,$7,now())",
        &[&t.id, &f.title, &f.description, &e, &cts, &amount, &price],
    ).await { return fail(&err.to_string()); }
    Redirect::to("/products/all").into_response()
}
