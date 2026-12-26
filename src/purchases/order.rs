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
    common::Templates,
    products::models::AmountPrice,
    products::views::id_products,
    purchases::models::{FormPurchases, PurchasesCls},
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
fn valid_amount(v: Option<i32>) -> bool {
    v.map(|x| (1..=100).contains(&x)).unwrap_or(true)
}
fn mul(a: Option<i32>, b: Option<i32>) -> Option<i32> {
    a.zip(b).and_then(|(x, y)| x.checked_mul(y))
}

pub async fn get_order(
    headers: HeaderMap,
    Path(id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Ok(number) = id.parse::<i32>() else {
        return err_page(&templates, "order", "bad id").into_response();
    };
    let p = match id_products(i.pool.clone(), number).await {
        Ok(v) => v,
        Err(e) => return err_page(&templates, "order", &e.unwrap_or_default()).into_response(),
    };
    let mut c = Context::new();
    c.insert("t", &t);
    c.insert("i", &p);
    render(&templates, "order", &c).into_response()
}

pub async fn post_order(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    Form(f): Form<FormPurchases>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let fail = |msg: &str| err_page(&templates, "order", msg).into_response();
    let prod = match id_products(i.pool.clone(), f.product_id).await {
        Ok(v) => v,
        Err(e) => return fail(&e.unwrap_or_default()),
    };

    if ![f.a_container, f.a_boxes, f.a_carton, f.a_units]
        .iter()
        .all(|v| valid_amount(*v))
    {
        return fail("amounts must be within 1..=100");
    }
    if [f.a_container, f.a_boxes, f.a_carton, f.a_units]
        .iter()
        .all(|v| v.is_none())
    {
        return fail("choose at least one amount");
    }

    let amount = serde_json::to_value(AmountPrice {
        container: f.a_container,
        boxes: f.a_boxes,
        carton: f.a_carton,
        units: f.a_units,
    })
    .unwrap_or_default();
    let kv: AmountPrice =
        serde_json::from_value(prod.price.clone().unwrap_or_default()).unwrap_or(AmountPrice {
            container: None,
            boxes: None,
            carton: None,
            units: None,
        });
    let price = serde_json::to_value(AmountPrice {
        container: mul(f.a_container, kv.container),
        boxes: mul(f.a_boxes, kv.boxes),
        carton: mul(f.a_carton, kv.carton),
        units: mul(f.a_units, kv.units),
    })
    .unwrap_or_default();

    let entity = PurchasesCls {
        user_id: t.id,
        product_id: f.product_id,
        amount: Some(amount),
        price: Some(price),
    };
    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string()),
    };
    // FIX: заказ сохраняется сразу; cookie-«корзина» не нужна
    if let Err(e) = pg.execute(
        "INSERT INTO purchases (user_id, product_id, categories, amount, price, created_at) VALUES ($1,$2,$3,$4,$5,now())",
        &[&entity.user_id, &entity.product_id, &prod.categories, &entity.amount, &entity.price],
    ).await { return fail(&e.to_string()); }
    Redirect::to("/purchases/all").into_response()
}
