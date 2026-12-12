use std::sync::Arc;
use axum::{
    extract::{State, Path},
    response::{Html, IntoResponse, Redirect},
    Extension,
};
use tera::Context;

use crate::{
    common::Templates,
    products::models::{FormSelect},
    products::views::{all_products, form_on_off, i_categories},
};


pub async fn get_all(
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> impl IntoResponse {

    let all = all_products(i.pool).await.unwrap();

    let mut context = Context::new();
    context.insert("all", &all);
    Html(templates.render("all_purchases", &context).unwrap())
}


pub async fn get_select(
    Extension(templates): Extension<Templates>,
) -> impl IntoResponse {
    Html(templates.render("select_purchases", &Context::new()).unwrap())
}

pub async fn post_select(
    axum_extra::extract::Form(f): axum_extra::extract::Form<FormSelect>,
) -> impl IntoResponse {

    let i = form_on_off(f).await;
    let s = serde_json::to_string(&i).unwrap();

    Redirect::to(&("/products/categories/".to_owned() + &s)).into_response()
}


pub async fn get_categories(
    Path(p): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> impl IntoResponse {

    let a: serde_json::Value = serde_json::from_str(&p).unwrap();
    println!(" a..{:?}", a[0]);

    let all = i_categories(
        i.pool, a[0].as_str(), a[1].as_str(), a[2].as_str(), a[3].as_str()
    ).await.unwrap();

    let mut context = Context::new();
    context.insert("all", &all);
    Html(templates.render("categories", &context).unwrap())
}