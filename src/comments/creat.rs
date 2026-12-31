//! Единое создание комментария в массиве `comments` (jsonb[]) любой таблицы.
//! post_creat_cmt — универсальный вход ({tab} из URL, ключ — числовой id);
//! post_creat_cmt_user — вход со страницы профиля (/account/user/{name}),
//! ключ — username владельца профиля из URL; логика — общая.

use axum::{
    extract::{Form, OriginalUri, Path, State},
    http::header::HeaderMap,
    response::{IntoResponse, Redirect, Response},
};
use std::sync::Arc;

use crate::{
    auth::models::{AuToken, AuthRedis},
    comments::handlers::auth_msg,
    comments::models::FormComment,
    comments::views::{self, Key, tab_name},
    photo::repository::add_msg,
};

/// Общий сценарий: вставка через единое ядро + одинаковая обработка ошибок.
async fn creat(
    i: &AuthRedis,
    t: &AuToken,
    key: Key<'_>,
    f: FormComment,
    tab: &str,
) -> Result<(), Response> {
    match views::insert_comment_key(i.pool.clone(), t.id, t.email.clone(), key, f, tab).await {
        Ok(_) => Ok(()),
        Err(e) => {
            Err(add_msg(
                e.unwrap_or_else(|| "db error".into()),
                "danger".into(),
                "/account/login".into(),
            )
            .await)
        }
    }
}

/// Универсальный вход: /creat-cmt/{tab}. Единое правило: ключ записи —
/// числовой id (f.to_id) для любой таблицы, включая users.
pub async fn post_creat_cmt(
    headers: HeaderMap,
    Path(tab): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    OriginalUri(original_uri): OriginalUri,
    Form(f): Form<FormComment>,
) -> Response {
    let t = match auth_msg(&i, headers).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let Some(tab) = tab_name(&tab) else {
        return add_msg("bad table".into(), "danger".into(), "/account/login".into()).await;
    };
    let key = Key::Id(f.to_id.unwrap_or_default());
    if let Err(r) = creat(&i, &t, key, f, tab).await {
        return r;
    }
    Redirect::to(original_uri.path()).into_response()
}

/// Вход со страницы профиля (маршрут /account/user/{name} из routes_account).
/// Владелец записи — username из URL (можно комментировать и чужой профиль).
pub async fn post_creat_cmt_user(
    headers: HeaderMap,
    Path(name): Path<String>,
    State(i): State<Arc<AuthRedis>>,
    OriginalUri(original_uri): OriginalUri,
    Form(f): Form<FormComment>,
) -> Response {
    let t = match auth_msg(&i, headers).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    if let Err(r) = creat(&i, &t, Key::Name(&name), f, "users").await {
        return r;
    }
    Redirect::to(original_uri.path()).into_response()
}