use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use chrono::serde::ts_seconds_option;

use crate::util::date_config::date_format;


#[derive(Debug, Deserialize, Serialize)]
pub struct Title {
    pub title: String,
}
#[derive(Serialize)]
pub struct Schedule {
    pub id:          i32,
    pub user_id:     i32,
    pub title:       String,
    pub description: Option<String>,
    pub st_hour:     Option<NaiveDateTime>,
    pub en_hour:     Option<NaiveDateTime>,
    pub hours:       Option<Vec<NaiveDateTime>>,
    pub occupied:    Option<Vec<NaiveDateTime>>,
    pub places:      Option<Vec<i32>>,
    pub non_places:  Option<Vec<i32>>,
    pub completed:   bool,
    #[serde(with = "date_format")]
    pub created_at:  DateTime<Utc>,
    #[serde(with = "ts_seconds_option")]
    pub updated_at:  Option<DateTime<Utc>>,
}

#[derive(Serialize)]
pub struct Places {
    pub id: i32,
    pub user_id: i32,
    pub title: String,
    pub description: Option<String>,
    pub hours: Option<Vec<NaiveDateTime>>,
    pub places: Option<Vec<i32>>,
    pub non_places: Option<Vec<i32>>,
    pub completed: bool,
    #[serde(with = "date_format")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "ts_seconds_option")]
    pub updated_at: Option<DateTime<Utc>>,
}


#[derive(Serialize, Default)]
pub struct Tickets {
    pub to_schedule: i32,
    pub title:       String,
    pub record_h:    NaiveDateTime,
    pub places:      Vec<i32>,
}

#[derive(Serialize)]
pub struct Recording {
    pub id:          i32,
    pub user_id:     i32,
    pub to_schedule: i32,
    pub record_d:    Option<NaiveDate>,
    pub record_h:    Option<NaiveDateTime>,
    pub places:      Option<Vec<i32>>,
    pub tickets:     Option<Value>,
    pub completed:   bool,
    #[serde(with = "date_format")]
    pub created_at:  DateTime<Utc>,
    #[serde(with = "ts_seconds_option")]
    pub updated_at:  Option<DateTime<Utc>>,
}

// FIX (A6): axum_extra::Form (serde_html_form) сам собирает повторяющиеся ключи
// "list" и "places" в Vec — flatten/deserialize_list не нужен.
// places строками: пустой <input name="places"> ("places=") больше не роняет
// всю форму в 422; числа парсятся и проверяются в schedule::creat.
#[derive(Debug, Deserialize, Serialize)]
pub struct FormSch {
    pub title:       String,
    pub description: Option<String>,
    pub st_hour:     Option<String>,
    pub en_hour:     Option<String>,
    #[serde(default)]
    pub places:      Option<Vec<String>>,
    #[serde(default)]
    pub list:        Option<Vec<String>>,
}

#[derive(Deserialize, Serialize)]
pub struct FormSelect {
    pub to_schedule: i32,
    pub record_h:    NaiveDateTime, // значение рендерится serde-ом ВСЕГДА с секундами — парсится корректно
}

#[derive(Deserialize, Serialize)]
pub struct FormPlaces {
    pub to_schedule: i32,
    pub record_h:    NaiveDateTime,
    pub places:      Vec<i32>,
    pub on_off:      Vec<String>,
}