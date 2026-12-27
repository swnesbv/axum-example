use axum::http::header::{COOKIE, HeaderMap};
use jwt_simple::prelude::*;

use crate::{auth::models::AuToken, common::pct_decode};

/// Чтение ключа не блокирует runtime. `Err(None)` больше не используется.
pub async fn a_read(path: String) -> Result<Vec<u8>, Option<std::io::Error>> {
    match tokio::fs::read(path).await {
        Ok(bytes) => Ok(bytes),
        Err(err) => Err(Some(err)),
    }
}

/// RSA-OAEP уходит в blocking-пул: на вызывающем worker'е его выполнять нельзя.
///
/// Расшифровка не доказывает автора. Публичным ключом можно собрать JWE
/// с любыми claims. После `Ok` сверьте `claims.custom` с пользователем в БД
/// и с email из Redis — эта функция только расшифровывает.
pub async fn b_claims(
    key: &[u8],
    visit: String,
) -> Result<JWTClaims<AuToken>, Option<jwt_simple::Error>> {
    let key = key.to_vec();
    let decrypted =
        tokio::task::spawn_blocking(move || -> Result<JWTClaims<AuToken>, jwt_simple::Error> {
            let k = RsaOaepDecryptionKey::from_der(&key)?;
            k.decrypt_token::<AuToken>(&visit, None)
        })
        .await;

    match decrypted {
        Ok(Ok(claims)) => Ok(claims),
        Ok(Err(err)) => Err(Some(err)),
        Err(err) => Err(Some(jwt_simple::Error::msg(format!(
            "spawn_blocking: {err}"
        )))),
    }
}

/// Первое значение cookie. Все заголовки `Cookie`, ключ без пробелов,
/// `split_once` не режет `=` внутри значения. Не-UTF-8 заголовки пропускаются.
fn cookie_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}

pub async fn cookie_check(headers: HeaderMap) -> bool {
    headers.get(COOKIE).is_some()
}

/// Нет cookie — пустая строка, не слово `"None"`.
pub async fn get_cookie(name: String, headers: HeaderMap) -> String {
    cookie_value(&headers, &name).unwrap_or("").to_string()
}

/// Нет такого имени — `None`, а не `Some("")`.
pub async fn some_cookie(name: String, headers: HeaderMap) -> Option<String> {
    cookie_value(&headers, &name).map(str::to_string)
}

/// Flash `to_msg` пишется как `pct_encode(текст),pct_encode(уровень)`.
/// Декодируем обе части; старые ASCII-cookie без '%' читаются как раньше.
pub async fn read_msg(headers: HeaderMap) -> Result<Option<Vec<String>>, Option<String>> {
    let Some(token) = cookie_value(&headers, "to_msg") else {
        return Ok(None);
    };
    if token.is_empty() {
        return Ok(None);
    }
    let (text, level) = token.rsplit_once(',').unwrap_or((token, "danger"));
    let text = pct_decode(text);
    let level = pct_decode(level);
    if text.is_empty() {
        return Ok(None);
    }
    Ok(Some(vec![text, level]))
}


pub async fn parse_cookie(
    name: String,
    headers: HeaderMap,
) -> Result<Option<String>, Option<String>> {
    if headers.get(COOKIE).is_none() {
        return Ok(None);
    }

    let mut any_utf8 = false;
    for value in headers.get_all(COOKIE).iter() {
        let Ok(s) = value.to_str() else {
            continue;
        };
        any_utf8 = true;
        if let Some((_, v)) = s
            .split(';')
            .filter_map(|kv| kv.trim().split_once('='))
            .find(|(k, _)| *k == name)
        {
            return Ok(Some(v.to_string()));
        }
    }

    if !any_utf8 {
        return Err(Some("cookie header is not valid UTF-8".to_string()));
    }
    Ok(None)
}
