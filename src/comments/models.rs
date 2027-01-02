//! Единые модели комментариев. Хранилище одно: колонка `comments` типа JSONB
//! (массив объектов) во всех таблицах из views::TABS.
//!
//! Правила полей:
//! - `id`      — id комментария, всегда строка (старые числовые id читаются как строки);
//! - `to_id`   — числовой id записи-владельца (алиасы `tab_id`/`name_id` — чтение старых документов);
//! - `name`    — username владельца записи, если ключ записи — username (users), иначе пусто;
//! - `user_id` + `email` — автор комментария.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};

use crate::util::dt;

/// Текст, который остаётся после «мягкого» удаления комментария.
pub const DELETED_MSG: &str = "deleted comment";

/// id комментария: принимает и строку, и число — всегда строка.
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

/// Комментарий — единственная модель для всех таблиц.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cmt {
    #[serde(deserialize_with = "de_id")]
    pub id: String,
    pub user_id: i32,
    #[serde(default, alias = "tab_id", alias = "name_id")]
    pub to_id: i32,
    pub email: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub msg: String,
    #[serde(default)]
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

impl VecCmt {
    /// Количество комментариев — для счётчика на странице.
    pub fn len(&self) -> usize {
        self.comments.len()
    }

    /// Пустой ли список.
    pub fn is_empty(&self) -> bool {
        self.comments.is_empty()
    }
}

/// Форма создания комментария — единая для всех страниц и таблиц.
/// Поле формы может называться `msg` или `comment` (старые шаблоны).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct FormCmt {
    #[serde(default, alias = "comment")]
    pub msg: String,
}

/// Форма правки комментария — единая для всех таблиц.
/// `completed` — строка: HTML-чекбокс шлёт "on" либо поле отсутствует.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct FormCmtUpdate {
    #[serde(default)]
    pub msg: Option<String>,
    #[serde(default)]
    pub completed: Option<String>,
}
