use axum::{
    Extension,
    extract::{Path, State},
    http::header::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{
    auth::models::AuthRedis,
    common::Templates,
    products::models::{FormSelect, Products},
    products::views::{form_on_off, i_categories},
    purchases::views::all_purchases,
};

fn render(t: &Tera, name: &str, ctx: &Context) -> Html<String> {
    Html(
        t.render(name, ctx)
            .unwrap_or_else(|e| format!("template error: {e}")),
    )
}

pub async fn get_all(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let all = match all_purchases(i.pool.clone(), t.id).await {
        Ok(v) => v,
        Err(e) => {
            let mut c = Context::new();
            c.insert("err", &e.unwrap_or_default());
            return render(&templates, "all_purchases", &c).into_response();
        }
    };
    let mut c = Context::new();
    c.insert("t", &t);
    c.insert("all", &all);
    render(&templates, "all_purchases", &c).into_response()
}

pub async fn get_select(Extension(templates): Extension<Templates>) -> impl IntoResponse {
    render(&templates, "select_purchases", &Context::new())
}

pub async fn post_select(
    axum_extra::extract::Form(f): axum_extra::extract::Form<FormSelect>,
) -> impl IntoResponse {
    let i = form_on_off(f).await;
    let s = serde_json::to_string(&i).unwrap_or_else(|_| "[]".into());
    Redirect::to(&format!("/products/categories/{s}")).into_response()
}

pub async fn get_categories(
    Path(p): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let arr: Vec<String> = serde_json::from_str::<Vec<Option<String>>>(&p)
        .unwrap_or_default()
        .into_iter()
        .map(|x| x.unwrap_or_default())
        .collect();
    let g = |n: usize| arr.get(n).map(|s| s.as_str()).filter(|s| !s.is_empty());
    let all: Vec<Products> = i_categories(i.pool.clone(), g(0), g(1), g(2), g(3))
        .await
        .unwrap_or_default();
    let mut c = Context::new();
    c.insert("all", &all);
    render(&templates, "categories_products", &c).into_response() // FIX: имя шаблона как в products
}
