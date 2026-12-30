//! Числовые обёртки над единым repository.rs (Key::Id) — для совместимости
//! с прежними путями импорта. Отдельной логики нет: одна реализация
//! правки/удаления обслуживает все таблицы и оба типа ключа.

use crate::{
    comments::models::FormUpdateCmt,
    comments::repository,
    comments::views::Key,
    common::PgPool,
};

/// Удалить комментарий `cid` у записи `name_id` (любая таблица).
pub async fn cmt_del(
    pool: PgPool,
    name_id: &i32,
    cid: &str,
    tab: &str,
) -> Result<u64, Option<String>> {
    repository::cmt_del(pool, Key::Id(*name_id), cid, tab).await
}

/// Заменить текст/статус комментария `cid` у записи `name_id` (любая таблица).
pub async fn replace_cms(
    pool: PgPool,
    name_id: &i32,
    cid: &str,
    f: FormUpdateCmt,
    tab: &str,
) -> Result<u64, Option<String>> {
    repository::replace_cms(pool, Key::Id(*name_id), cid, f, tab).await
}