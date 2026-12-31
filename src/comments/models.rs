//! Единые модели комментариев — один источник для всех таблиц и хранилищ.
//!
//! Схемы хранения (единообразие jsonb и jsonb[]):
//! - `comments jsonb[]` — массив (все таблицы из views::TABS);
//! - `cmtjson jsonb` (массив) и `dict jsonb` (словарь, ключ = id) — store.rs.
//!
//! Cmt унифицирован:
//! - `id` — строка; старые числовые id из JsCmt читаются как строки;
//! - `to_id` — id записи-владельца комментария (алиас `tab_id` для старых данных);
//! - `name` — username владельца записи (таблица users), `name_id` — id записи
//!   (остальные таблицы). Автор комментария — `user_id` + `email`.
//! Оба поля #[serde(default)] — старые записи любой схемы читаются без миграции.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};

use crate::util::dt;

/// Сообщение, которое остаётся после «мягкого» удаления комментария.
pub const DELETED_MSG: &str = "deleted comment";

/// id комментария: принимает и строку, и число (наследие JsCmt) — всегда строка.
fn de_id<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Id {
        S(String),
        N(i64),
    }
    Ok(match Id::deserialize(d)? {
        Id::S(s) => s,
        Id::N(n) => n.to_string(),
    })
}

/// Комментарий — единый для массива `comments` и jsonb-хранилищ `cmtjson`/`dict`.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cmt {
    #[serde(deserialize_with = "de_id")]
    pub id: String,
    pub user_id: i32,
    #[serde(alias = "tab_id", default)]
    pub to_id: i32,
    pub email: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub name_id: i32,
    pub msg: String,
    pub completed: bool,
    #[serde(with = "dt")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "dt::option", default)]
    pub updated_at: Option<DateTime<Utc>>,
}

/// Обёртка для шаблонов: `{% for c in cmt.comments %}` — единая для всех хранилищ.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct VecCmt {
    pub comments: Vec<Cmt>,
}

/// Алиасы совместимости: раньше jsonb-хранилища имели отдельную модель.
pub type JsCmt = Cmt;
pub type JsVecCmt = VecCmt;

/// Форма нового комментария для массива `comments`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct FormComment {
    pub to_id: Option<i32>,
    #[serde(default)]
    pub len_cmt: i32,
    pub comment: Option<String>,
}

/// Форма нового комментария для `cmtjson`/`dict`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct FormJson {
    pub msg: String,
}

/// Форма правки комментария (общая для всех хранилищ).
/// `completed` — строка: HTML-чекбокс шлёт "on" либо поле отсутствует.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct FormUpdateCmt {
    pub msg: Option<String>,
    pub completed: Option<String>,
}