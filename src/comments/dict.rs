//! Хранилище `dict` (jsonb-словарь: ключ = id комментария). Тонкая обёртка
//! над единым ядром store.rs (Store::Dict): отдельной логики нет, сигнатуры
//! зеркальны cmtjson.rs. Таблицы с колонкой — store::TABS (по миграциям).
//! Комментарии schedule живут в едином массиве comments (views.rs).

use crate::{
    comments::models::{Cmt, FormJson, FormUpdateCmt, VecCmt},
    comments::store::{self, Store},
    common::PgPool,
};

pub const TABS: [&str; 1] = store::TABS;

/// Проверка имени таблицы по белому списку хранилища.
pub fn tab_ok(tab: &str) -> bool {
    Store::Dict.tab_ok(tab)
}

/// Все комментарии записи `to_id`, новые сверху.
pub async fn all_cmt(
    pool: PgPool,
    to_id: i32,
    tab: &str,
) -> Result<Option<VecCmt>, Option<String>> {
    store::all_cmt(pool, to_id, tab, Store::Dict).await
}

/// Один комментарий записи по числовому id комментария.
pub async fn id_cmt(pool: PgPool, to_id: i32, cid: i32, tab: &str) -> Result<Cmt, Option<String>> {
    store::id_cmt(pool, to_id, &cid.to_string(), tab, Store::Dict).await
}

/// Добавить комментарий (ключ и id = max+1; транзакция + FOR UPDATE).
pub async fn creat_cmt(
    pool: PgPool,
    to_id: i32,
    user_id: i32,
    email: String,
    f: FormJson,
    tab: &str,
) -> Result<u64, Option<String>> {
    store::creat_cmt(pool, to_id, user_id, email, f, tab, Store::Dict).await
}

/// Правка сообщения/статуса (права проверяет обработчик через can_edit).
pub async fn update_cmt(
    pool: PgPool,
    to_id: i32,
    cid: i32,
    f: FormUpdateCmt,
    tab: &str,
) -> Result<u64, Option<String>> {
    store::update_cmt(pool, to_id, &cid.to_string(), f, tab, Store::Dict).await
}

/// «Мягкое» удаление: сообщение заменяется на DELETED_MSG, запись остаётся.
pub async fn del_cmt(
    pool: PgPool,
    to_id: i32,
    cid: i32,
    tab: &str,
) -> Result<u64, Option<String>> {
    store::del_cmt(pool, to_id, &cid.to_string(), tab, Store::Dict).await
}