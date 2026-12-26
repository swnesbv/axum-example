use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::{
    Extension,
    body::Body,
    extract::{Form, State},
    http::header::HeaderMap,
    http::{Response, StatusCode},
    response::{Html, IntoResponse},
};
use rand::distr::{Alphanumeric, SampleString};
use redis::AsyncCommands;

use argon2::{Argon2, password_hash::PasswordVerifier};
use jwt_simple::prelude::*;
use tera::{Context, Tera};

use crate::{
    auth::models::{AuToken, AuthRedis, FormLogin, KeyEmail},
    auth::views::read_msg,
    common::Templates,
};

const SESSION_TTL_SECS: u64 = 7200; // Redis TTL, Max-Age cookie и срок токена совпадают
const GENERIC_LOGIN_ERROR: &str = "Неверный email или пароль";

// ---------------------------------------------------------------- helpers

/// Рендер страницы логина с нужным HTTP-статусом (без паники при ошибке шаблона).
fn login_page(
    templates: &Tera,
    status: StatusCode,
    key: &'static str,
    msg: &str,
) -> (StatusCode, Html<String>) {
    let mut context = Context::new();
    context.insert(key, msg);
    let body = templates
        .render("login", &context)
        .unwrap_or_else(|e| format!("template error: {e}"));
    (status, Html(body))
}

/// Внутренняя ошибка: подробности в лог, пользователю — общий текст.
fn internal_error(
    templates: &Tera,
    what: &str,
    err: impl std::fmt::Display,
) -> (StatusCode, Html<String>) {
    eprintln!("login: {what}: {err}");
    login_page(
        templates,
        StatusCode::INTERNAL_SERVER_ERROR,
        "err",
        "Сервис временно недоступен, попробуйте позже",
    )
}

/// Email используется как имя каталога: без разделителей и `..`.
/// (Та же проверка, что в check.rs. Лучше сделать её `pub` там и импортировать.)
fn is_path_component_safe(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 254
        && !s.contains('/')
        && !s.contains('\\')
        && !s.contains('\0')
        && s != "."
        && !s.contains("..")
}

/// Генерация RSA-ключа и шифрование токена — тяжёлая CPU-работа,
/// выполняется в blocking-пуле. Возвращает (DER приватного ключа, токен).
fn make_credentials(obj: AuToken) -> Result<(Vec<u8>, String), String> {
    let de_key = RsaOaepDecryptionKey::generate(2048).map_err(|e| e.to_string())?;
    let der = de_key.to_der().map_err(|e| e.to_string())?;
    let en_key = de_key.encryption_key();
    let claims = Claims::with_custom_claims(obj, Duration::from_secs(SESSION_TTL_SECS));
    let token = en_key.encrypt(claims).map_err(|e| e.to_string())?;
    Ok((der, token))
}

/// Запись приватного ключа с правами 0600 (на unix).
fn write_key_file(path: &Path, der: &[u8]) -> std::io::Result<()> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(path)?;
    file.write_all(der)?;
    file.flush()
}

fn cookie(name: &str, value: &str) -> String {
    let secure = dotenvy::var("COOKIE_SECURE")
        .map(|v| v == "1")
        .unwrap_or(false);
    format!(
        "{name}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={SESSION_TTL_SECS}{}",
        if secure { "; Secure" } else { "" }
    )
}

// --------------------------------------------------------------- handlers

pub async fn get_login(
    headers: HeaderMap,
    Extension(templates): Extension<Templates>,
) -> impl IntoResponse {
    // Нет cookie `to_msg` — это нормальный случай, а не повод для паники.
    let msg = read_msg(headers).await.ok().flatten();

    let mut context = Context::new();
    context.insert("msg", &msg); // Option<Vec<String>>: None -> null в шаблоне
    let body = templates
        .render("login", &context)
        .unwrap_or_else(|e| format!("template error: {e}"));
    Html(body)
}

pub async fn post_login(
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    Form(f): Form<FormLogin>,
) -> Result<Response<Body>, (StatusCode, Html<String>)> {
    // --- 1. Один запрос вместо трёх ---
    let pg = i
        .pool
        .get()
        .await
        .map_err(|e| internal_error(&templates, "pg pool", e))?;

    let row = pg
        .query_opt(
            "SELECT id, email, username, status, password FROM users WHERE email=$1",
            &[&f.email],
        )
        .await
        .map_err(|e| internal_error(&templates, "select user", e))?;
    drop(pg); // соединение освобождаем до тяжёлых операций

    // Неизвестный email и неверный пароль неразличимы для клиента.
    let Some(row) = row else {
        return Err(login_page(
            &templates,
            StatusCode::UNAUTHORIZED,
            "for_password",
            GENERIC_LOGIN_ERROR,
        ));
    };

    let user_id: i32 = row.get(0);
    let email: String = row.get(1);
    let username: String = row.get(2);
    let status: Vec<String> = row.get(3);
    let pass_hash: String = row.get(4);

    // --- 2. Проверка пароля (argon2 — в blocking-пуле, хеш в лог не пишем) ---
    let password = f.password;
    let verified = tokio::task::spawn_blocking(move || {
        Argon2::default()
            .verify_password(password.as_bytes(), pass_hash.as_str())
            .is_ok()
    })
    .await
    .map_err(|e| internal_error(&templates, "argon2 task", e))?;

    if !verified {
        return Err(login_page(
            &templates,
            StatusCode::UNAUTHORIZED,
            "for_password",
            GENERIC_LOGIN_ERROR,
        ));
    }

    // Email из БД будет именем каталога — проверяем его так же, как check.rs.
    if !is_path_component_safe(&email) {
        return Err(internal_error(&templates, "unsafe email for path", &email));
    }

    // --- 3. Ключ и токен ---
    let obj = AuToken {
        id: user_id,
        email: email.clone(),
        username,
        status,
    };
    let (der, token) = tokio::task::spawn_blocking(move || make_credentials(obj))
        .await
        .map_err(|e| internal_error(&templates, "credentials task", e))?
        .map_err(|e| internal_error(&templates, "credentials", e))?;

    // Идентификаторы сессии: длинные, из криптостойкого генератора.
    let dialogue = Alphanumeric.sample_string(&mut rand::rng(), 24);
    let sess = Alphanumeric.sample_string(&mut rand::rng(), 32);

    // --- 4. Файл ключа: PathBuf (как в check.rs), права 0600 ---
    let sstr = dotenvy::var("Sstr").map_err(|e| internal_error(&templates, "Sstr not set", e))?;
    let dir = PathBuf::from(&sstr).join(&email);
    match tokio::fs::remove_dir_all(&dir).await {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(internal_error(&templates, "remove old key dir", e)),
    }
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| internal_error(&templates, "create key dir", e))?;

    let key_path = dir.join(format!("{dialogue}.der"));
    tokio::task::spawn_blocking(move || write_key_file(&key_path, &der))
        .await
        .map_err(|e| internal_error(&templates, "key write task", e))?
        .map_err(|e| internal_error(&templates, "write key", e))?;

    // --- 5. Redis: сессия ---
    let mut rs = i
        .conn
        .get()
        .await
        .map_err(|e| internal_error(&templates, "redis pool", e))?;
    let value = serde_json::to_string(&KeyEmail {
        key: dialogue,
        email,
    })
    .map_err(|e| internal_error(&templates, "serialize session", e))?;
    rs.set_ex::<&str, &str, ()>(&sess, &value, SESSION_TTL_SECS)
        .await
        .map_err(|e| internal_error(&templates, "redis set_ex", e))?;

    // --- 6. Ответ ---
    Response::builder()
        .status(StatusCode::FOUND)
        .header("Location", "/")
        .header("Set-Cookie", cookie("visit", &token))
        .header("Set-Cookie", cookie("sess", &sess))
        .body(Body::empty())
        .map_err(|e| internal_error(&templates, "build response", e))
}
