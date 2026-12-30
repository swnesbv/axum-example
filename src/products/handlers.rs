use axum::{
    Extension,
    extract::{Form, OriginalUri, Path, State},
    http::header::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
use chrono::Utc;
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{
    auth::models::AuthRedis,
    common::Templates,
    comments::views_id::{insert_comment, len_cmt, i_comments},
    comments::models_id::FormComment,
    photo::repository::add_msg,
    products::models::{FormSelect, ProductsSlider},
    products::repository::slider_products,
    products::views::{all_products, user_products, form_on_off, i_categories, i_cts, id_products},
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

pub async fn get_all(
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let all = match all_products(i.pool.clone()).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "all_products", &e.unwrap_or_default()).into_response();
        }
    };
    let mut c = Context::new();
    c.insert("all", &all);
    render(&templates, "all_products", &c).into_response()
}

pub async fn get_user_products(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        // нет сессии / нет токена -> на логин
        Ok(None) | Err(None) => return Redirect::to("/account/login").into_response(),
        // ошибка с сообщением -> страница ошибки
        Err(Some(e)) => return err_page(&templates, "user_products", &e).into_response(),
    };

    let all = match user_products(i.pool.clone(), t.id).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "user_products", &e.unwrap_or_default()).into_response();
        }
    };

    let mut c = Context::new();
    c.insert("all", &all);
    render(&templates, "user_products", &c).into_response()
}

pub async fn get_detail(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {

    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        // нет сессии / нет токена -> на логин
        Ok(None) | Err(None) => return Redirect::to("/account/login").into_response(),
        // ошибка с сообщением -> страница ошибки
        Err(Some(e)) => return err_page(&templates, "detail_products", &e).into_response(),
    };

    let Ok(number) = id.parse::<i32>() else {
        return err_page(&templates, "detail_products", "bad id").into_response();
    };
    let p = match id_products(i.pool.clone(), number).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "detail_products", &e.unwrap_or_default()).into_response();
        }
    };
    let s = slider_products(i.pool.clone(), number)
        .await
        .unwrap_or(ProductsSlider {
            id: 0,
            user_id: 0,
            to_product: number,
            title: vec![],
            description: vec![],
            img: vec![],
            completed: false,
            created_at: Utc::now(),
            updated_at: None,
        });
    let n = len_cmt(i.pool.clone(), &number, "products").await.unwrap_or(0);
    let cmt = i_comments(i.pool.clone(), &number, "products")
        .await
        .unwrap_or(None);

    let mut c = Context::new();
    c.insert("t", &t);
    c.insert("i", &p);
    c.insert("s", &s);
    c.insert("len_cmt", &n);
    c.insert("cmt", &cmt);
    c.insert("number", &number);
    render(&templates, "detail_products", &c).into_response()
}
pub async fn post_creat_cmt_products(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    OriginalUri(original_uri): OriginalUri,
    Form(f): Form<FormComment>,
) -> impl IntoResponse {

    let number = id.parse::<i32>().unwrap_or(0);

    let t = match i.ctx(headers).await {
        Ok(Some(expr)) => expr,
        Ok(None) | Err(None) => return Err(Redirect::to("/account/login").into_response()),
        Err(Some(err)) => {
            return Err(add_msg(
                err.to_string(),
                "danger".to_string(),
                "/account/login".to_string(),
            )
            .await);
        }
    };

    let result = insert_comment(i.pool.clone(), t.id, t.email, number, f, "products").await;
    match result {
        Ok(expr) => expr,
        Err(None) => return Err(Redirect::to("/account/login").into_response()),
        Err(Some(err)) => {
            return Err(add_msg(
                "insert comment..! ".to_string() + &err.to_string(),
                "danger".to_string(),
                "/account/login".to_string(),
            )
            .await);
        }
    };
    Ok(Redirect::to(original_uri.path()).into_response())
}


pub async fn get_select(Extension(templates): Extension<Templates>) -> impl IntoResponse {
    render(&templates, "select_products", &Context::new())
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
    // FIX: безопасный парсинг JSON +补齐 до 4 элементов
    let arr: Vec<String> = serde_json::from_str::<Vec<Option<String>>>(&p)
        .unwrap_or_default()
        .into_iter()
        .map(|x| x.unwrap_or_default())
        .collect();
    let g = |n: usize| arr.get(n).map(|s| s.as_str()).filter(|s| !s.is_empty());
    let all = match i_categories(i.pool.clone(), g(0), g(1), g(2), g(3)).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "categories_products", &e.unwrap_or_default())
                .into_response();
        }
    };
    let mut c = Context::new();
    c.insert("all", &all);
    render(&templates, "categories_products", &c).into_response()
}

pub async fn get_cts(
    Path(p): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let b: Vec<String> = p.split(',').map(str::to_string).collect();
    let all = match i_cts(i.pool.clone(), Some(b)).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "cts_products", &e.unwrap_or_default()).into_response();
        }
    };
    let mut c = Context::new();
    c.insert("all", &all);
    render(&templates, "cts_products", &c).into_response()
}
