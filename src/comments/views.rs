//! Единый слой чтения комментариев: колонка `comments` JSONB (массив объектов).
//! Здесь же — белый список таблиц, нормализация имени таблицы и ключа записи
//! из сегментов URL, распаковка/упаковка документа. Запись — в repository.rs.

use serde_json::Value;
use tokio_postgres::{Row, types::ToSql};

use crate::{
    comments::models::{Cmt, VecCmt},
    common::PgPool,
};

/// Белый список таблиц для подстановки в SQL (защита от инъекций).
/// У каждой таблицы есть колонка comments JSONB (см. migrations).
pub const TABS: [&str; 11] = [
    "users",
    "article",
    "products",
    "purchases",
    "provision_d",
    "provision_h",
    "booking",
    "schedule",
    "recording",
    "groups",
    "subscriptions",
];

/// Проверка имени таблицы по белому списку.
pub fn tab_ok(tab: &str) -> bool {
    TABS.contains(&tab)
}

/// Сегмент маршрута → каноническое имя таблицы ("user" → "users").
/// Возвращает только статические имена из TABS.
pub fn tab_name(seg: &str) -> Option<&'static str> {
    let seg = if seg == "user" { "users" } else { seg };
    TABS.iter().copied().find(|t| *t == seg)
}

/// Единый ключ записи: username или числовой id.
#[derive(Clone, Copy, Debug)]
pub enum Key<'a> {
    Name(&'a str),
    Id(i32),
}

impl Key<'_> {
    /// Колонка ключа.
    pub fn column(&self) -> &'static str {
        match self {
            Key::Name(_) => "username",
            Key::Id(_) => "id",
        }
    }

    /// WHERE-условие с номером параметра: `username=$n` / `id=$n`.
    pub fn clause(&self, n: usize) -> String {
        format!("{}=${n}", self.column())
    }

    /// Значение ключа как SQL-параметр.
    /// `n` здесь `&&str`: `ToSql` реализован для `&str`, поэтому `&&str`
    /// корректно приводится к `&dyn ToSql + Sync` (НЕ `*n`).
    pub fn param(&self) -> &(dyn ToSql + Sync) {
        match self {
            Key::Name(n) => n,
            Key::Id(id) => id,
        }
    }

    /// Ключ строкой — для URL и шаблонов.
    pub fn seg(&self) -> String {
        match self {
            Key::Name(n) => n.to_string(),
            Key::Id(id) => id.to_string(),
        }
    }
}

/// Ключ записи из сегмента URL: числовой id подходит любой таблице,
/// username — только users.
pub fn parse_key<'a>(tab: &str, seg: &'a str) -> Result<Key<'a>, &'static str> {
    if let Ok(id) = seg.parse::<i32>() {
        return Ok(Key::Id(id));
    }
    if tab == "users" && !seg.is_empty() {
        return Ok(Key::Name(seg));
    }
    Err("bad id")
}

/// Распаковка колонки `comments` (JSONB-массив). NULL/не массив → пустой список.
pub fn read_comments(row: &Row) -> Result<Vec<Cmt>, Option<String>> {
    let doc: Option<Value> = row.try_get("comments").map_err(|e| Some(e.to_string()))?;
    let items = match doc {
        Some(Value::Array(a)) => a,
        _ => vec![],
    };
    items
        .into_iter()
        .map(|v| serde_json::from_value::<Cmt>(v).map_err(|e| Some(e.to_string())))
        .collect()
}

/// Упаковка списка комментариев обратно в документ `comments`.
pub fn write_comments(list: &[Cmt]) -> Result<Value, Option<String>> {
    serde_json::to_value(list).map_err(|e| Some(e.to_string()))
}

/// Комментарии записи из БД (без сортировки).
async fn row_comments(pool: &PgPool, tab: &str, key: Key<'_>) -> Result<Vec<Cmt>, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_opt(
            &format!("SELECT comments FROM {tab} WHERE {}", key.clause(1)),
            &[key.param()],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let row = row.ok_or_else(|| Some("record not found".to_string()))?;
    read_comments(&row)
}

/// Все комментарии записи, новые сверху.
pub async fn list_cmt(pool: PgPool, tab: &str, key: Key<'_>) -> Result<VecCmt, Option<String>> {
    let mut comments = row_comments(&pool, tab, key).await?;
    comments.sort_by_key(|c| std::cmp::Reverse(c.created_at));
    Ok(VecCmt { comments })
}

/// Один комментарий записи по id комментария.
pub async fn id_cmt(
    pool: PgPool,
    tab: &str,
    key: Key<'_>,
    cid: &str,
) -> Result<Cmt, Option<String>> {
    row_comments(&pool, tab, key)
        .await?
        .into_iter()
        .find(|c| c.id == cid)
        .ok_or_else(|| Some("comment not found".into()))
}

/// Количество комментариев записи.
pub async fn len_cmt(pool: PgPool, tab: &str, key: Key<'_>) -> Result<i32, Option<String>> {
    Ok(row_comments(&pool, tab, key).await?.len() as i32)
}
