//! Числовые обёртки над единым ядром views.rs (Key::Id).
//! Отдельной логики здесь нет: те же функции, тот же белый список,
//! та же модель — отличается только тип ключа. Сигнатуры сохранены
//! для внешнего кода (products::handlers и др.).

use crate::{
    comments::models::{Cmt, FormComment, VecCmt},
    comments::views::{
        Key, arrayposition_key, id_cmt_key, insert_comment_key, len_cmt_key, list_cmt_key,
    },
    common::PgPool,
};

pub use super::views::{read_comments_pub, tab_name, tab_ok, TABS};

/// Один комментарий записи `id` по id комментария `cid` (любая таблица).
pub async fn id_cmt(pool: PgPool, id: &i32, cid: &str, tab: &str) -> Result<Cmt, Option<String>> {
    id_cmt_key(pool, &Key::Id(*id), cid, tab).await
}

/// Позиция комментария в массиве (1-based), ключ — числовой id.
pub async fn arrayposition(
    pool: PgPool,
    id: &i32,
    cid: &str,
    tab: &str,
) -> Result<usize, Option<String>> {
    arrayposition_key(pool, &Key::Id(*id), cid, tab).await
}

/// Количество комментариев записи, ключ — числовой id.
pub async fn len_cmt(pool: PgPool, id: &i32, tab: &str) -> Result<i32, Option<String>> {
    len_cmt_key(pool, &Key::Id(*id), tab).await
}

/// Добавить комментарий (владелец — числовой id).
pub async fn insert_comment(
    pool: PgPool,
    user: i32,
    email: String,
    name_id: i32,
    f: FormComment,
    tab: &str,
) -> Result<u64, Option<String>> {
    insert_comment_key(pool, user, email, Key::Id(name_id), f, tab).await
}

/// Комментарии записи по числовому id, новые сверху.
pub async fn list_cmt(
    pool: PgPool,
    number: i32,
    tab: &str,
) -> Result<Option<VecCmt>, Option<String>> {
    list_cmt_key(pool, &Key::Id(number), tab).await
}

/// Комментарии записи по числовому id, новые сверху.
pub async fn i_comments(
    pool: PgPool,
    id: &i32,
    tab: &str,
) -> Result<Option<VecCmt>, Option<String>> {
    list_cmt_key(pool, &Key::Id(*id), tab).await
}