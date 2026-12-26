use std::path::PathBuf;

use axum::http::header::{HeaderMap, COOKIE};
use redis::AsyncCommands;

use crate::{
    auth::models::{AuToken, KeyEmail},
    auth::views::{a_read, b_claims},
    common::RedisPool,
};

/// Возвращает значение cookie по имени.
/// - читает все заголовки `Cookie` (а не только первый);
/// - `split_once('=')` сохраняет значение, даже если в нём есть `=`;
/// - не паникует на не-ASCII значениях (такие заголовки пропускаются).
pub fn cookie_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}

/// Допустимый идентификатор сессии / имени ключа: только [A-Za-z0-9], разумная длина.
fn is_token_safe(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Допустимый компонент пути (email как имя каталога): без разделителей и `..`.
fn is_path_component_safe(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 254
        && !s.contains('/')
        && !s.contains('\\')
        && !s.contains('\0')
        && s != "."
        && !s.contains("..")
}

/// Проверка авторизации по cookie `sess` (Redis) и `visit` (зашифрованный токен).
///
/// - `Ok(Some(token))` — пользователь авторизован;
/// - `Ok(None)` — гость, нет/просрочена сессия, невалидный токен или ключ;
/// - `Err(Some(msg))` — сбой инфраструктуры (Redis, конфигурация, файловая система).
///
/// Неавторизованный пользователь больше никогда не получает `AuToken::default()`.
pub async fn in_check(
    conn: RedisPool,
    headers: HeaderMap,
) -> Result<Option<AuToken>, Option<String>> {
    // --- cookie ---
    let Some(session) = cookie_value(&headers, "sess") else {
        return Ok(None);
    };
    let Some(visit) = cookie_value(&headers, "visit") else {
        return Ok(None);
    };
    if !is_token_safe(session) || visit.is_empty() {
        return Ok(None);
    }

    // --- Redis: сессия ---
    let mut rds = conn.get().await.map_err(|e| Some(e.to_string()))?;
    let raw: Option<String> = rds
        .get(session)
        .await
        .map_err(|e| Some(e.to_string()))?;
    let Some(raw) = raw else {
        return Ok(None); // сессии нет или истёк TTL
    };
    let Ok(j) = serde_json::from_str::<KeyEmail>(&raw) else {
        return Ok(None); // повреждённая запись
    };

    // --- путь к ключу: защита от path traversal ---
    if !is_token_safe(&j.key) || !is_path_component_safe(&j.email) {
        return Ok(None);
    }
    let sstr = dotenvy::var("Sstr").map_err(|e| Some(format!("Sstr: {e}")))?;
    let path = PathBuf::from(sstr)
        .join(&j.email)
        .join(format!("{}.der", j.key));
    let path = path.to_string_lossy().into_owned();

    // --- ключ и расшифровка токена ---
    let key = match a_read(path).await {
        Ok(bytes) => bytes,
        // ключа нет (например, его заменил более новый вход) — не авторизован
        Err(Some(e)) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(Some(e)) => return Err(Some(e.to_string())),
        Err(None) => return Ok(None),
    };
    let claims = match b_claims(&key, visit.to_owned()).await {
        Ok(c) => c,
        // токен просрочен, подделан или не подходит к ключу
        Err(_) => return Ok(None),
    };

    let token = claims.custom;
    if token.id <= 0 || token.username.is_empty() {
        return Ok(None);
    }
    if token.email != j.email { return Ok(None) }
    Ok(Some(token))
}