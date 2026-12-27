use crate::{
    common::{PgPool, pct_encode},
    photo::models::Collections,
    products::models::ProductsSlider,
};
use axum::{
    body::Body,
    http::{
        HeaderValue, Response, StatusCode,
        header::{LOCATION, SET_COOKIE},
    },
};
use serde_json::Value;

fn to_vec(v: Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

pub async fn slider_id(
    pool: PgPool,
    id: i32,
    user_id: i32,
) -> Result<ProductsSlider, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let i = pg
        .query_one(
            "SELECT * FROM slider WHERE id=$1 AND user_id=$2;",
            &[&id, &user_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(ProductsSlider {
        id: i.get("id"),
        user_id: i.get("user_id"),
        to_product: i
            .try_get::<_, Option<i32>>("to_product")
            .map_err(|e| Some(e.to_string()))?
            .unwrap_or(0),
        title: to_vec(i.get("title")),
        description: to_vec(i.get("description")),
        img: to_vec(i.get("img")),
        completed: i.get("completed"),
        created_at: i.get("created_at"),
        updated_at: i.get("updated_at"),
    })
}
pub async fn zip_collection(
    pool: PgPool,
    user_id: i32,
) -> Result<Vec<Collections>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg
        .query("SELECT * FROM collections WHERE user_id=$1;", &[&user_id])
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(rows
        .iter()
        .map(|i| Collections {
            id: i.get("id"),
            user_id: i.get("user_id"),
            to_product: i
                .try_get::<_, Option<i32>>("to_product")
                .ok()
                .flatten()
                .unwrap_or(0),
            img: to_vec(i.get("img")),
            completed: i.get("completed"),
            created_at: i.get("created_at"),
            updated_at: i.get("updated_at"),
        })
        .collect())
}
pub async fn sl_photo(pool: PgPool, id: i32) -> Result<Option<Vec<String>>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_one("SELECT img FROM slider WHERE id=$1;", &[&id])
        .await
        .map_err(|e| Some(e.to_string()))?;
    let v: Option<Value> = row.get("img");
    Ok(Some(to_vec(v.unwrap_or(Value::Null))))
}

pub fn del_msg(
    err: String, alert: String, url: String
) -> Response<Body> {

    // FIX: кириллица в заголовке -> http::Error(InvalidHeaderValue) -> паника unwrap.
    // Кодируем текст и уровень ПО ОТДЕЛЬНОСТИ: разделитель ',' остаётся живым
    // для rsplit_once(',') в read_msg.
    let token = format!("{},{}", pct_encode(&err), pct_encode(&alert));
    let cookie = format!("to_msg={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age=60");

    // Ответ собираем без builder/unwrap — паника невозможна в принципе.
    let mut resp = Response::new(Body::empty());
    *resp.status_mut() = StatusCode::FOUND;
    resp.headers_mut().insert(
        LOCATION,
        HeaderValue::from_str(&url).unwrap_or_else(|_| HeaderValue::from_static("/")),
    );
    if let Ok(v) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().insert(SET_COOKIE, v);
    }
    resp
}

pub async fn add_msg(err: String, alert: String, url: String) -> Response<Body> {
    del_msg(err, alert, url)
}
