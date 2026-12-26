use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier},
};
use axum::{
    Extension,
    body::Body,
    extract::{Form, Path, State},
    http::{StatusCode, header::HeaderMap},
    response::{Html, IntoResponse, Redirect, Response},
};
use redis::AsyncCommands;
use std::path::PathBuf;
use std::sync::Arc;
use tera::{Context, Tera};

use crate::{
    auth::check::cookie_value,
    auth::models::{AuthRedis, KeyEmail},
    common::Templates,
    profile::models::{FormNewUser, FormPasswordChange, FormUpdateUser},
    profile::views::{del_admin, del_user, update_details},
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
fn is_path_component_safe(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 254
        && !s.contains('/')
        && !s.contains('\\')
        && !s.contains('\0')
        && s != "."
        && !s.contains("..")
}
fn hash_blocking(password: String) -> Result<String, String> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| e.to_string())
}
fn clear_cookies() -> Response<Body> {
    Response::builder()
        .status(StatusCode::FOUND)
        .header("Location", "/account/login")
        .header(
            "Set-Cookie",
            "visit=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0",
        )
        .header(
            "Set-Cookie",
            "sess=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0",
        )
        .body(Body::empty())
        .unwrap()
}

pub async fn get_signup(Extension(templates): Extension<Templates>) -> impl IntoResponse {
    render(&templates, "signup", &Context::new())
}

pub async fn post_signup(
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    Form(f): Form<FormNewUser>,
) -> Response {
    let fail = |msg: &str| err_page(&templates, "signup", msg).into_response();
    if !is_path_component_safe(&f.email) || !f.email.contains('@') {
        return fail("bad email");
    }
    if f.username.trim().is_empty() || f.username.len() > 64 {
        return fail("bad username");
    }
    if f.password.len() < 8 {
        return fail("password must be at least 8 chars");
    }

    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string()),
    };
    let exists = pg
        .query_opt(
            "SELECT 1 FROM users WHERE email=$1 OR username=$2",
            &[&f.email, &f.username],
        )
        .await;
    match exists {
        Ok(Some(_)) => return fail("email or username already exists"),
        Ok(None) => {}
        Err(e) => return fail(&e.to_string()),
    }
    drop(pg);

    let hashed = match tokio::task::spawn_blocking(move || hash_blocking(f.password.clone())).await
    {
        Ok(Ok(h)) => h,
        Ok(Err(e)) => return fail(&format!("hash: {e}")),
        Err(e) => return fail(&format!("hash task: {e}")),
    };
    let status: Vec<String> = vec![];
    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string()),
    };
    if let Err(e) = pg.execute(
        "INSERT INTO users (email, username, password, status, created_at) VALUES ($1,$2,$3,$4,now())",
        &[&f.email, &f.username, &hashed, &status],
    ).await {
        return fail(&format!("insert: {e}"));
    }
    Redirect::to("/account/login").into_response()
}

pub async fn get_update_user(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return Redirect::to("/account/login").into_response(),
        Err(Some(e)) => return err_page(&templates, "update_account", &e).into_response(),
    };
    let user = match update_details(i.pool.clone(), t.id).await {
        Ok(u) => u,
        Err(e) => {
            return err_page(&templates, "update_account", &e.unwrap_or_default()).into_response();
        }
    };
    let mut ctx = Context::new();
    ctx.insert("i", &user);
    render(&templates, "update_account", &ctx).into_response()
}

pub async fn post_update_user(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    Form(f): Form<FormUpdateUser>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let fail = |msg: &str| err_page(&templates, "update_account", msg).into_response();
    if !is_path_component_safe(&f.email) || f.username.trim().is_empty() {
        return fail("bad email/username");
    }
    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string()),
    };
    match pg
        .query_opt(
            "SELECT 1 FROM users WHERE (email=$1 OR username=$2) AND id<>$3",
            &[&f.email, &f.username, &t.id],
        )
        .await
    {
        Ok(Some(_)) => return fail("email or username already exists"),
        Ok(None) => {}
        Err(e) => return fail(&e.to_string()),
    }
    if let Err(e) = pg
        .execute(
            "UPDATE users SET email=$2, username=$3, updated_at=now() WHERE id=$1",
            &[&t.id, &f.email, &f.username],
        )
        .await
    {
        return fail(&e.to_string());
    }
    clear_cookies()
}

pub async fn get_password_change(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return Redirect::to("/account/login").into_response(),
        Err(Some(e)) => return err_page(&templates, "password_change", &e).into_response(),
    };
    let user = match update_details(i.pool.clone(), t.id).await {
        Ok(u) => u,
        Err(e) => {
            return err_page(&templates, "password_change", &e.unwrap_or_default()).into_response();
        }
    };
    let mut ctx = Context::new();
    ctx.insert("user", &user);
    render(&templates, "password_change", &ctx).into_response()
}

pub async fn post_password_change(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    Form(f): Form<FormPasswordChange>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let fail = |msg: &str| err_page(&templates, "password_change", msg).into_response();
    if f.password.len() < 8 {
        return fail("password must be at least 8 chars");
    }
    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string()),
    };
    let row = match pg
        .query_opt("SELECT password FROM users WHERE id=$1", &[&t.id])
        .await
    {
        Ok(Some(r)) => r,
        Ok(None) => return fail("user not found"),
        Err(e) => return fail(&e.to_string()),
    };
    let old_hash: String = row.get(0);
    drop(pg);
    let old = f.old_password.clone();
    let ok = tokio::task::spawn_blocking(move || {
        Argon2::default()
            .verify_password(old.as_bytes(), old_hash.as_str())
            .is_ok()
    })
    .await
    .unwrap_or(false);
    if !ok {
        return fail("old password is incorrect");
    }

    let hashed = match tokio::task::spawn_blocking(move || hash_blocking(f.password.clone())).await
    {
        Ok(Ok(h)) => h,
        Ok(Err(e)) => return fail(&format!("hash: {e}")),
        Err(e) => return fail(&format!("hash task: {e}")),
    };
    let pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => return fail(&e.to_string()),
    };
    if let Err(e) = pg
        .execute(
            "UPDATE users SET password=$2, updated_at=now() WHERE id=$1",
            &[&t.id, &hashed],
        )
        .await
    {
        return fail(&e.to_string());
    }
    clear_cookies()
}

/// POST /account/delete-user/{user_id} — удаление только через POST (CSRF).
pub async fn del_user_handler(
    headers: HeaderMap,
    Path(user_id): Path<String>,
    State(i): State<Arc<AuthRedis>>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let Ok(number) = user_id.parse::<i32>() else {
        return Redirect::to("/account/users").into_response();
    };
    let res = if t.status.iter().any(|s| s == "admin") {
        del_admin(i.pool.clone(), number).await
    } else {
        del_user(i.pool.clone(), number, t.email.clone()).await
    };
    if res.is_err() {
        return Redirect::to("/account/users").into_response();
    }
    if number == t.id {
        return clear_cookies();
    }
    Redirect::to("/account/users").into_response()
}

/// GET /account/logout — гасит сессию в Redis, удаляет каталог ключа и cookie.
pub async fn logout(headers: HeaderMap, State(i): State<Arc<AuthRedis>>) -> Response<Body> {
    if let Some(sess) = cookie_value(&headers, "sess").map(str::to_owned)
        && let Ok(mut rs) = i.conn.get().await
    {
        let raw: Option<String> = rs.get(&sess).await.ok().flatten();
        let _: redis::RedisResult<()> = rs.del(&sess).await;
        if let Some(raw) = raw
            && let Ok(k) = serde_json::from_str::<KeyEmail>(&raw)
            && let Ok(sstr) = dotenvy::var("Sstr")
        {
            let _ = tokio::fs::remove_dir_all(PathBuf::from(sstr).join(&k.email)).await;
        }
    }
    Response::builder()
        .status(StatusCode::FOUND)
        .header("Location", "/")
        .header(
            "Set-Cookie",
            "visit=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0",
        )
        .header(
            "Set-Cookie",
            "sess=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0",
        )
        .body(Body::empty())
        .unwrap()
}
