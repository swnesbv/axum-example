//! Единый слой чтения/записи массива `comments` (jsonb[]) для ВСЕХ таблиц.
//! Таблица — параметр (`tab`) из белого списка TABS; ключ записи — единый
//! тип Key: username (users) или числовой id (остальные таблицы, а также
//! users по id). Здесь же — общая десериализация и нормализация имени таблицы
//! из сегмента маршрута; views_id — тонкие числовые обёртки над этим ядром.

use chrono::Utc;
use rand::distr::{Alphanumeric, SampleString};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio_postgres::{Row, types::ToSql};

use crate::{
    comments::models::{Cmt, FormComment, VecCmt},
    common::PgPool,
};

/// Единый белый список таблиц для подстановки в SQL (защита от инъекций).
/// У всех этих таблиц в миграциях есть колонка comments JSONB[].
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
/// Возвращает только статические имена из TABS — в SQL не попадает
/// пользовательский ввод.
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
    pub fn param(&self) -> &(dyn ToSql + Sync) {
        match self {
            Key::Name(n) => n,
            Key::Id(id) => id,
        }
    }
}

/// Общая десериализация колонки `comments` (jsonb[]). NULL → пустой список.
pub fn read_comments<T: DeserializeOwned>(row: &Row) -> Result<Vec<T>, Option<String>> {
    let v: Option<Vec<Value>> = row.try_get("comments").map_err(|e| Some(e.to_string()))?;
    match v {
        Some(a) => a
            .into_iter()
            .map(|x| serde_json::from_value::<T>(x).map_err(|e| Some(e.to_string())))
            .collect(),
        None => Ok(vec![]),
    }
}

/// Комментарии записи (единый Cmt: и `name`, и `name_id`).
pub fn read_comments_pub(row: &Row) -> Result<Vec<Cmt>, Option<String>> {
    read_comments(row)
}

/// Все комментарии записи `key` в таблице `tab`.
async fn comments_row(pool: &PgPool, key: &Key<'_>, tab: &str) -> Result<Vec<Cmt>, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_one(
            &format!("SELECT comments FROM {tab} WHERE {}", key.clause(1)),
            &[key.param()],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    read_comments_pub(&row)
}

/// Один комментарий записи `key` по id комментария `cid` (любая таблица).
pub async fn id_cmt_key(
    pool: PgPool,
    key: &Key<'_>,
    cid: &str,
    tab: &str,
) -> Result<Cmt, Option<String>> {
    comments_row(&pool, key, tab)
        .await?
        .into_iter()
        .find(|c| c.id == cid)
        .ok_or_else(|| Some("comment not found".into()))
}

/// Позиция комментария в массиве (1-based, для SQL; любая таблица).
pub async fn arrayposition_key(
    pool: PgPool,
    key: &Key<'_>,
    cid: &str,
    tab: &str,
) -> Result<usize, Option<String>> {
    comments_row(&pool, key, tab)
        .await?
        .iter()
        .position(|c| c.id == cid)
        .map(|p| p + 1)
        .ok_or_else(|| Some("comment not found".into()))
}

/// Количество комментариев записи (любая таблица).
pub async fn len_cmt_key(pool: PgPool, key: &Key<'_>, tab: &str) -> Result<i32, Option<String>> {
    Ok(comments_row(&pool, key, tab).await?.len() as i32)
}

/// Комментарии записи, новые сверху (любая таблица).
pub async fn list_cmt_key(
    pool: PgPool,
    key: &Key<'_>,
    tab: &str,
) -> Result<Option<VecCmt>, Option<String>> {
    let mut comments = comments_row(&pool, key, tab).await?;
    comments.sort_by_key(|a| std::cmp::Reverse(a.created_at));
    Ok(Some(VecCmt { comments }))
}

/// Добавить комментарий к записи `f.to_id` любой таблицы.
/// Единое правило владельца: для всех таблиц, кроме users, ключ записи —
/// числовой id (Key::Id(to_id)); для users ключ передаётся явно (username
/// со страницы профиля либо id). WHERE строится по тому же ключу.
pub async fn insert_comment_key(
    pool: PgPool,
    user: i32,
    email: String,
    key: Key<'_>,
    f: FormComment,
    tab: &str,
) -> Result<u64, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let to_id = f.to_id.unwrap_or_default();
    let key = if tab == "users" { key } else { Key::Id(to_id) };
    let (name, name_id) = match key {
        Key::Name(n) => (n.to_string(), 0),
        Key::Id(id) => (String::new(), id),
    };
    let v = Cmt {
        id: Alphanumeric.sample_string(&mut rand::rng(), 6),
        user_id: user,
        to_id,
        email,
        name,
        name_id,
        msg: f.comment.unwrap_or_default(),
        completed: false,
        created_at: Utc::now(),
        updated_at: None,
    };
    let cmt = serde_json::to_value(v).map_err(|e| Some(e.to_string()))?;
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    pg.execute(
        &format!(
            "UPDATE {tab} SET comments=ARRAY_APPEND(COALESCE(comments,'{{}}'::jsonb[]), $1) WHERE {}",
            key.clause(2)
        ),
        &[&cmt, key.param()],
    )
    .await
    .map_err(|e| Some(e.to_string()))
}

// ---- Обёртки с ключом-username (сохраняют прежние сигнатуры) ----

/// Один комментарий записи `name` (username) по id комментария `cid`.
pub async fn id_cmt(pool: PgPool, name: &str, cid: &str, tab: &str) -> Result<Cmt, Option<String>> {
    id_cmt_key(pool, &Key::Name(name), cid, tab).await
}

/// Позиция комментария в массиве (1-based), ключ — username.
pub async fn arrayposition(
    pool: PgPool,
    name: &str,
    cid: &str,
    tab: &str,
) -> Result<usize, Option<String>> {
    arrayposition_key(pool, &Key::Name(name), cid, tab).await
}

/// Количество комментариев записи, ключ — username.
pub async fn len_cmt(pool: PgPool, name: &str, tab: &str) -> Result<i32, Option<String>> {
    len_cmt_key(pool, &Key::Name(name), tab).await
}

/// Комментарии записи по числовому id, новые сверху.
pub async fn list_cmt(
    pool: PgPool,
    number: i32,
    tab: &str,
) -> Result<Option<VecCmt>, Option<String>> {
    list_cmt_key(pool, &Key::Id(number), tab).await
}

/// Комментарии записи по username, новые сверху.
pub async fn i_comments(
    pool: PgPool,
    name: &str,
    tab: &str,
) -> Result<Option<VecCmt>, Option<String>> {
    list_cmt_key(pool, &Key::Name(name), tab).await
}

/// Добавить комментарий (владелец записи — username; для не-users таблиц
/// ядро нормализует ключ к числовому id записи).
pub async fn insert_comment(
    pool: PgPool,
    user: i32,
    email: String,
    name: String,
    f: FormComment,
    tab: &str,
) -> Result<u64, Option<String>> {
    insert_comment_key(pool, user, email, Key::Name(&name), f, tab).await
}

impl FormComment {
    /// Удобная обёртка над insert_comment (единственный impl для формы).
    pub async fn insert_cmt(
        self,
        pool: PgPool,
        user: i32,
        email: String,
        name: String,
        tab: &str,
    ) -> Result<u64, Option<String>> {
        insert_comment(pool, user, email, name, self, tab).await
    }
}