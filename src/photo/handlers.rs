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
    photo::models::FormUpdateSlider,
    photo::repository::{sl_photo, slider_id, zip_collection},
};

const MAX_SLIDES: usize = 10;
const MAX_TITLE_CHARS: usize = 200;
const MAX_DESC_CHARS: usize = 2000;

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
fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
fn img_path_ok(p: &str, prefixes: &[String]) -> bool {
    !p.contains("..") && !p.contains('\\') && prefixes.iter().any(|x| p.starts_with(x.as_str()))
}

pub async fn get_update_slider(
    headers: HeaderMap,
    Path((id, _)): Path<(i32, i32)>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return Redirect::to("/account/login").into_response(),
        Err(Some(e)) => return err_page(&templates, "update_slider", &e).into_response(),
    };
    let slider = match slider_id(i.pool.clone(), id, t.id).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "update_slider", &e.unwrap_or_default()).into_response();
        }
    };
    let collection = match zip_collection(i.pool.clone(), t.id).await {
        Ok(v) => v,
        Err(e) => {
            return err_page(&templates, "update_slider", &e.unwrap_or_default()).into_response();
        }
    };
    let mut ctx = Context::new();
    ctx.insert("t", &t);
    ctx.insert("i", &slider);
    ctx.insert("collection", &collection);
    render(&templates, "update_slider", &ctx).into_response()
}

pub async fn post_update_slider(
    headers: HeaderMap,
    Path((id, to_product)): Path<(i32, i32)>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    axum_extra::extract::Form(f): axum_extra::extract::Form<FormUpdateSlider>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let fail = |msg: &str| err_page(&templates, "update_slider", msg).into_response();
    if f.on_off.len() != f.img.len() {
        return fail("некорректная форма");
    }

    let prefixes = [
        format!("/assets/photo/slider/{}/", t.id),
        format!("/assets/photo/slider/{}/", t.email),
    ];
    // FIX: title/description фильтруются по тем же индексам, что и img
    let mut path = Vec::new();
    let mut title = Vec::new();
    let mut description = Vec::new();
    for (idx, (on, img)) in f.on_off.iter().zip(f.img.iter()).enumerate() {
        if on != "1" {
            continue;
        }
        if !img_path_ok(img, &prefixes) {
            return fail("недопустимый путь к картинке");
        }
        if path.len() >= MAX_SLIDES {
            break;
        }
        path.push(img.clone());
        title.push(clip(
            f.title.get(idx).map(String::as_str).unwrap_or(""),
            MAX_TITLE_CHARS,
        ));
        description.push(clip(
            f.description.get(idx).map(String::as_str).unwrap_or(""),
            MAX_DESC_CHARS,
        ));
    }
    let vec_p = serde_json::to_value(&path).unwrap_or_default();
    let vec_t = serde_json::to_value(&title).unwrap_or_default();
    let vec_d = serde_json::to_value(&description).unwrap_or_default();

    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string()),
    };
    if let Err(e) = pg.execute(
        "UPDATE slider SET title=$3, description=$4, img=$5, updated_at=now() WHERE id=$1 AND user_id=$2",
        &[&id, &t.id, &vec_t, &vec_d, &vec_p],
    ).await { return fail(&e.to_string()); }
    Redirect::to(&format!("/products/detail/{to_product}")).into_response()
}

pub async fn get_collections(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return Redirect::to("/account/login").into_response(),
        Err(Some(e)) => return err_page(&templates, "collections", &e).into_response(),
    };
    let all = match zip_collection(i.pool.clone(), t.id).await {
        Ok(v) => v,
        // FIX: шаблон collections, а не update_slider
        Err(e) => {
            return err_page(&templates, "collections", &e.unwrap_or_default()).into_response();
        }
    };
    let mut ctx = Context::new();
    ctx.insert("all", &all);
    ctx.insert("t", &t);
    render(&templates, "collections", &ctx).into_response()
}

pub async fn get_slider_photo(
    Path(id): Path<i32>,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let imgs = match sl_photo(i.pool.clone(), id).await {
        Ok(v) => v.unwrap_or_default(),
        Err(e) => {
            return err_page(&templates, "slider_photo", &e.unwrap_or_default()).into_response();
        }
    };
    let mut ctx = Context::new();
    ctx.insert("i", &imgs);
    render(&templates, "slider_photo", &ctx).into_response()
}
