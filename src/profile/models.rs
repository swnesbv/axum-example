use axum::{body::Body, http::Response};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::util::dt;

#[derive(Serialize)]
pub struct NaUser {
    pub username: String,
}
#[derive(Serialize)]
pub struct EmUser {
    pub email: String,
}

#[derive(Clone, Serialize)]
pub struct ListUser {
    pub id: i32,
    pub email: String,
    pub username: String,
    pub img: Option<String>,
    pub status: Vec<String>,
    #[serde(with = "dt")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "dt::option", default)]
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, Serialize)]
pub struct FormNewUser {
    pub email: String,
    pub username: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct UpdateUser {
    pub email: String,
    pub username: String,
    #[serde(with = "dt::option", default)]
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, Serialize)]
pub struct FormUpdateUser {
    pub email: String,
    pub username: String,
}

#[derive(Serialize)]
pub struct PasswordChange {
    pub password: String,
    #[serde(with = "dt::option", default)]
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, Serialize)]
pub struct FormPasswordChange {
    pub old_password: String,
    pub password: String,
}

pub enum EnumError {
    ResBody(Response<Body>),
    ErrString(String),
}
