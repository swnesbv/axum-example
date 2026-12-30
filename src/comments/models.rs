//! Единые модели комментариев — один источник для всех таблиц и хранилищ.
//!
//! Схемы хранения:
//! - `comments json/jsonb[]` — массив (все таблицы из views::TABS);
//! - `cmtjson jsonb` (массив) и `dict jsonb` (словарь) — JsCmt.
//!
//! Cmt унифицирован: содержит и `name` (username владельца, таблицы users),
//! и `name_id` (числовой id владельца, остальные таблицы). Оба поля
//! #[serde(default)] — старые записи любой из схем читаются без миграции.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::util::dt;

/// Сообщение, которое остаётся после «мягкого» удаления комментария.
pub const DELETED_MSG: &str = "deleted comment";

/// Комментарий из массива `comments` — единый для всех таблиц.
/// Для users заполняется `name`, для id-таблиц — `name_id`.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cmt {
    pub id: String,
    pub user_id: i32,
    pub tab_id: i32,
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

/// Обёртка для шаблонов: `{% for c in cmt.comments %}`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct VecCmt {
    pub comments: Vec<Cmt>,
}

/// Комментарий из jsonb-хранилищ `cmtjson` (массив) и `dict` (словарь).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct JsCmt {
    pub id: i32,
    pub to_id: i32,
    pub user_id: i32,
    pub tab_id: i32,
    pub email: String,
    pub name: String,
    pub msg: String,
    pub completed: bool,
    #[serde(with = "dt")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "dt::option", default)]
    pub updated_at: Option<DateTime<Utc>>,
}

/// Обёртка для шаблонов: `{% for c in cmt.comments %}`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct JsVecCmt {
    pub comments: Vec<JsCmt>,
}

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