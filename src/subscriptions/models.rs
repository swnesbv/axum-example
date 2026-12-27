use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::util::dt;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Key {
    pub email: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct ToDialogue {
    pub to_user: Option<i32>,
    pub additionally: Value,
    pub completed: bool,
}

#[derive(Clone, Default, Debug, Deserialize, Serialize)]
pub struct CheckSsc {
    pub id: i32,
    pub user_id: i32,
    pub to_user: Option<i32>,
    pub completed: bool,
}

#[derive(Clone, Default, Debug, Deserialize, Serialize)]
pub struct Subscription {
    pub id: i32,
    pub user_id: i32,
    pub title: String,
    pub description: Option<String>,
    pub to_user: Option<i32>,
    pub to_group: Option<i32>,
    pub dialogue: Option<String>,
    pub additionally: Value,
    pub completed: bool,
    #[serde(with = "dt")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "dt::option", default)]
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, Serialize)]
pub struct FormGroup {
    pub title: String,
    pub description: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub struct FormSsc {
    pub to_user: Option<i32>,
    pub to_group: Option<i32>,
}

#[derive(Deserialize, Serialize)]
pub struct FormResolution {
    pub id: i32,
    pub to_user: Option<i32>,
    pub to_group: Option<i32>,
}

#[derive(Serialize)]
pub struct Group {
    pub id: i32,
    pub user_id: i32,
    pub title: String,
    pub description: Option<String>,
    pub img: Option<String>,
    pub completed: bool,
    #[serde(with = "dt")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "dt::option", default)]
    pub updated_at: Option<DateTime<Utc>>,
}
