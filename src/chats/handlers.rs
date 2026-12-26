use axum::{
    Extension,
    extract::{OriginalUri, Path, Query, State},
    http::header::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{
    auth::views::read_msg,
    chats::models::{FormDel, GetParam, RoomChat, UserChat},
    chats::repository::{
        del_dialogue, del_public, total_dialogue, total_public, user_id_dialogue, user_id_public,
        vec_del_dialogue, vec_del_public,
    },
    common::Templates,
    pgnation::Paginate,
    photo::repository::del_msg,
};

// FIX: безопасный рендер вместо unwrap
fn render(t: &Tera, name: &str, ctx: &Context) -> Html<String> {
    Html(
        t.render(name, ctx)
            .unwrap_or_else(|e| format!("template error: {e}")),
    )
}
// FIX: выбор отмеченных чекбоксов без паники на parse
fn selected(on_off: &[String], to_del: &[i32]) -> Vec<i32> {
    on_off
        .iter()
        .zip(to_del.iter())
        .filter(|(c, _)| c.parse::<i32>().unwrap_or(0) == 1)
        .map(|(_, d)| *d)
        .collect()
}

pub async fn get_public_owner(
    headers: HeaderMap,
    Query(params): Query<GetParam>,
    State(i): State<Arc<UserChat>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers.clone()).await {
        Ok(Some(expr)) => expr,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Some(param) = params.page else {
        return Redirect::to("/public-chat/public-owner?page=1").into_response();
    };
    let page: i64 = param.parse().unwrap_or(1); // FIX: было unwrap

    let total = match total_public(i.pool.clone(), t.id).await {
        Ok(v) => v,
        Err(_) => return render(&templates, "public_owner", &Context::new()).into_response(),
    };
    let p = Paginate::new(page, 5, 5, total);
    let all = match user_id_public(i.pool.clone(), t.id, p.p.per_page, p.offset).await {
        Ok(v) => v,
        Err(_) => return render(&templates, "public_owner", &Context::new()).into_response(),
    };
    let msg = read_msg(headers).await.ok().flatten(); // FIX: без unwrap

    let mut ctx = Context::new();
    ctx.insert("msg", &msg);
    ctx.insert("cls", &t.id);
    ctx.insert("all", &all);
    ctx.insert("p", &p);
    ctx.insert("i", &t);
    render(&templates, "public_owner", &ctx).into_response()
}

pub async fn post_del_public(
    headers: HeaderMap,
    State(i): State<Arc<UserChat>>,
    OriginalUri(original_uri): OriginalUri,
    axum_extra::extract::Form(form): axum_extra::extract::Form<FormDel>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(expr)) => expr,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let e = selected(&form.on_off, &form.to_del);
    let _ = vec_del_public(i.pool.clone(), e.clone(), t.id).await;
    del_msg(
        format!("DELETE number: {:?} has been deleted.", e),
        "danger".into(),
        original_uri.to_string(),
    )
}

pub async fn get_dialogue_owner(
    headers: HeaderMap,
    Query(params): Query<GetParam>,
    State(i): State<Arc<RoomChat>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers.clone()).await {
        Ok(Some(expr)) => expr,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Some(param) = params.page else {
        return Redirect::to("/chat-room/dialogue-owner?page=1").into_response();
    };
    let page: i64 = param.parse().unwrap_or(1);
    let total = match total_dialogue(i.pool.clone(), t.id).await {
        Ok(v) => v,
        Err(_) => return render(&templates, "dialogue_owner", &Context::new()).into_response(),
    };
    let p = Paginate::new(page, 5, 5, total);
    let all = match user_id_dialogue(i.pool.clone(), t.id, p.p.per_page, p.offset).await {
        Ok(v) => v,
        Err(_) => return render(&templates, "dialogue_owner", &Context::new()).into_response(),
    };
    let msg = read_msg(headers).await.ok().flatten();
    let mut ctx = Context::new();
    ctx.insert("msg", &msg);
    ctx.insert("cls", &t.id);
    ctx.insert("all", &all);
    ctx.insert("p", &p);
    ctx.insert("i", &t);
    render(&templates, "dialogue_owner", &ctx).into_response()
}

pub async fn post_del_dialogue(
    headers: HeaderMap,
    State(i): State<Arc<RoomChat>>,
    OriginalUri(original_uri): OriginalUri,
    axum_extra::extract::Form(form): axum_extra::extract::Form<FormDel>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(expr)) => expr,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let e = selected(&form.on_off, &form.to_del);
    let _ = vec_del_dialogue(i.pool.clone(), e.clone(), t.id).await;
    del_msg(
        format!("DELETE number: {:?} has been deleted.", e),
        "danger".into(),
        original_uri.to_string(),
    )
}

pub async fn get_del_public(
    headers: HeaderMap,
    Path(p_int): Path<String>,
    State(i): State<Arc<UserChat>>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Ok(id_i) = p_int.parse::<i32>() else {
        return Redirect::to("/").into_response();
    }; // FIX
    let _ = del_public(i.pool.clone(), id_i, t.id).await;
    Redirect::to("/").into_response()
}
pub async fn get_del_dialogue(
    headers: HeaderMap,
    Path(p_int): Path<String>,
    State(i): State<Arc<RoomChat>>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(e)) => e,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Ok(id_i) = p_int.parse::<i32>() else {
        return Redirect::to("/").into_response();
    };
    let _ = del_dialogue(i.pool.clone(), id_i, t.id).await;
    Redirect::to("/").into_response()
}
