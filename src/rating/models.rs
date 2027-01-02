//! Общий автономный рейтинг: модели и whitelist оцениваемых таблиц.
//! Модуль не зависит от других доменов — как и comments, работает через tab/key.

use serde::{Deserialize, Serialize};

pub const TABS: &[&str] = &[
    "products",
    "article",
    "schedule",
    "provision_d",
    "provision_h",
    "booking",
    "groups",
    "users",
];

pub fn valid_tab(tab: &str) -> bool {
    TABS.contains(&tab)
}

/// key — id записи (или username для users): ограничиваем длину и алфавит.
pub fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Агрегат, который уходит в JSON и в JS-виджет.
#[derive(Debug, Default, Serialize)]
pub struct RatingAgg {
    pub key: String,
    pub avg: f64,
    pub votes: i64,
    pub my: Option<i16>,
}

#[derive(Debug, Deserialize)]
pub struct VoteForm {
    pub value: i16,
}

#[derive(Debug, Deserialize)]
pub struct BatchQuery {
    pub keys: String, // "1,2,3"
}
