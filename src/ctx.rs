//! Единая точка сборки контекста страницы.
//!
//! Всё, что читает `tps/base.html` (`t`, `msg`, `err`, `is_no`), кладётся здесь
//! и только здесь. Хендлеры больше не создают `Context::new()` — они получают
//! готовый `Page` экстрактором и добавляют только свои данные через `page.set(..)`.
//!
//! Поля `Page` приватные, публичного конструктора нет, а `render`/`err_page`
//! принимают `&Page` — забыть `t` (email в navbar) невозможно на уровне компиляции.

use std::{convert::Infallible, sync::Arc};

use axum::{
    extract::FromRequestParts,
    http::{HeaderValue, header::SET_COOKIE, request::Parts},
    response::{Html, IntoResponse, Redirect, Response},
};
use serde::Serialize;
use tera::{Context, Tera};

use crate::{
    auth::{
        check::in_check,
        models::{AuToken, AuthRedis},
        views::read_msg,
    },
    chats::models::{RoomChat, UserChat},
    common::RedisPool,
};

// ---------------------------------------------------------------------------
// Доступ к Redis из состояния приложения.
//
// Свой ЛОКАЛЬНЫЙ трейт вместо axum::extract::FromRef: `RedisPool` — чужой тип
// (`bb8::Pool<..>`), `FromRef` — чужой трейт, а `Arc<AuthRedis>` локальным типом
// не считается (Arc не #[fundamental]) => impl FromRef<Arc<..>> for RedisPool
// падает с E0117. Локальный трейт можно реализовать для любых чужих типов.
// ---------------------------------------------------------------------------

pub trait HasRedis {
    fn redis(&self) -> RedisPool;
}

impl HasRedis for AuthRedis {
    fn redis(&self) -> RedisPool {
        self.conn.clone()
    }
}
impl HasRedis for RoomChat {
    fn redis(&self) -> RedisPool {
        self.conn.clone()
    }
}
impl HasRedis for UserChat {
    fn redis(&self) -> RedisPool {
        self.conn.clone()
    }
}
/// Покрывающее правило для всех роутеров `.with_state(Arc<...>)`.
impl<T: HasRedis + ?Sized> HasRedis for Arc<T> {
    fn redis(&self) -> RedisPool {
        (**self).redis()
    }
}

// ---------------------------------------------------------------------------
// Контекст страницы
// ---------------------------------------------------------------------------

pub struct Page {
    ctx: Context,
    t: Option<AuToken>,
    msg: Option<Vec<String>>,
}

impl<S> FromRequestParts<S> for Page
where
    S: HasRedis + Send + Sync,
{
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let mut ctx = Context::new();

        // Ровно ОДИН in_check на запрос: Redis GET + чтение .der + JWE.
        // В хендлерах `i.ctx(headers)` / `state.ctx(headers)` больше не вызывать.
        let t = match in_check(state.redis(), parts.headers.clone()).await {
            Ok(t) => t,
            Err(Some(e)) => {
                ctx.insert("err", &e);
                None
            }
            Err(None) => {
                ctx.insert("is_no", "auth backend unavailable");
                None
            }
        };
        // Some(user) -> объект, None -> null: `{% if t %}` детерминированно ложно.
        ctx.insert("t", &t);

        // Flash из cookie `to_msg`: base.html ждёт msg[0] = текст, msg[1] = уровень.
        let msg = read_msg(parts.headers.clone()).await.ok().flatten();
        ctx.insert("msg", &msg);

        Ok(Self { ctx, t, msg })
    }
}

impl Page {
    /// Данные конкретной страницы: `page.set("all", &all)`.
    /// Возвращает `&mut Self`, чтобы можно было писать цепочкой.
    pub fn set<V: Serialize + ?Sized>(&mut self, key: &'static str, val: &V) -> &mut Self {
        self.ctx.insert(key, val);
        self
    }

    /// Посетитель как есть: `None` — гость.
    /// Обычно нужен `.cloned()`, чтобы не держать заимствование `page`.
    pub fn t(&self) -> Option<&AuToken> {
        self.t.as_ref()
    }

    /// Пользователь или готовый ответ-редирект на `/account/login`:
    /// `let t = match page.user() { Ok(t) => t, Err(r) => return r };`
    pub fn user(&self) -> Result<AuToken, Response> {
        self.t
            .clone()
            .ok_or_else(|| Redirect::to("/account/login").into_response())
    }

    /// Был ли flash — чтобы погасить cookie после показа.
    pub fn has_msg(&self) -> bool {
        self.msg.is_some()
    }

    /// Только для чтения (логи, отладка). Мутировать контекст — через `set`.
    pub fn context(&self) -> &Context {
        &self.ctx
    }

    /// Отдать страницу и сразу погасить flash-cookie, если он был показан.
    /// Аналог ручного `resp.headers_mut().append(SET_COOKIE, "to_msg=; Max-Age=0")`.
    pub fn finish(&self, t: &Tera, name: &str) -> Response {
        let mut resp = render(t, name, self).into_response();
        if self.msg.is_some() {
            resp.headers_mut().append(
                SET_COOKIE,
                HeaderValue::from_static("to_msg=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0"),
            );
        }
        resp
    }
}

// ---------------------------------------------------------------------------
// Рендер. Принимает только `Page` — контекст в обход экстрактора не собрать.
// `&Templates` (= &Arc<Tera>) приводится к &Tera автоматически.
// ---------------------------------------------------------------------------

/// Обычная страница: `render(&templates, "ssc_owner", &page).into_response()`
pub fn render(t: &Tera, name: &str, page: &Page) -> Html<String> {
    Html(
        t.render(name, &page.ctx)
            .unwrap_or_else(|e| format!("template error: {e}")),
    )
}

/// Страница ошибки: базовый контекст СОХРАНЯЕТСЯ (t/msg остаются), добавляется `err`.
/// Со статусом: `(StatusCode::FORBIDDEN, err_page(&templates, name, &page, msg)).into_response()`
pub fn err_page(t: &Tera, name: &str, page: &Page, msg: &str) -> Html<String> {
    let mut c = page.ctx.clone();
    c.insert("err", msg);
    Html(
        t.render(name, &c)
            .unwrap_or_else(|e| format!("template error: {e}")),
    )
}
