use dashmap::{DashMap, DashSet};
use serde::{Deserialize, Serialize};
use axum::{
    http::HeaderMap,
};
use tokio::sync::broadcast;
use chrono::{DateTime, Utc};

use crate::{
    util::date_config::date_format,
    common::{PgPool, RedisPool},
    auth::models::{AuToken},
    auth::check::in_check
};

async fn checked(
    conn: RedisPool,
    headers: HeaderMap,
) -> Result<Option<AuToken>, Option<String>> {
    match in_check(conn, headers).await {
        Ok(Some(user)) if user.id > 0 && !user.username.is_empty() => Ok(Some(user)),
        Ok(_) => Ok(None),
        Err(err) => Err(err),
    }
}

#[derive(Debug)]
pub struct RoomChat {
    pub rooms: DashMap<String, StateRoom>,
    pub pool:  PgPool,
    pub conn:  RedisPool
}
impl RoomChat {
    pub async fn ctx(
        &self,
        headers: HeaderMap,
    ) -> Result<Option<AuToken>, Option<String>> {
        checked(self.conn.clone(), headers).await
    }
}
#[derive(Debug)]
pub struct StateRoom {
    pub user_set: DashSet<String>,
    pub tx:       broadcast::Sender<String>,
}
impl StateRoom {
    pub fn new() -> Self {
        Self {
            user_set: DashSet::new(),
            tx:       broadcast::channel(100).0,
        }
    }
}
impl Default for StateRoom {
    fn default() -> Self {
        Self::new()
    }
}

//..
#[derive(Debug)]
pub struct UserChat {
    pub user_set: DashSet<String>,
    pub tx:       broadcast::Sender<String>,
    pub pool:     PgPool,
    pub conn:     RedisPool
}
impl UserChat {
    pub async fn ctx(
        &self,
        headers: HeaderMap,
    ) -> Result<Option<AuToken>, Option<String>> {
        checked(self.conn.clone(), headers).await
    }
}


#[derive(Serialize, Deserialize)]
pub struct Connect {
    pub username: String,
    pub channel:  String,
}

#[derive(Deserialize, Serialize)]
pub struct Msg {
    pub id:  String,
    pub txt: String,
}

#[derive(Serialize, Deserialize)]
pub struct Public {
    pub id:         i32,
    pub user_id:    i32,
    pub joined:     Option<String>,
    pub came_out:   Option<String>,
    pub message:    Option<String>,
    #[serde(with = "date_format")]
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Room {
    pub id:         i32,
    pub user_id:    i32,
    pub joined:     Option<String>,
    pub came_out:   Option<String>,
    pub message:    Option<String>,
    pub room:       String,
    #[serde(with = "date_format")]
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct DialogueChat {
    pub user_id: i32,
    pub to_user: Option<i32>,
}


#[derive(Deserialize, Serialize)]
pub struct FormDel {
    pub to_del: Vec<i32>,
    pub on_off: Vec<String>,
}


#[derive(Deserialize, Serialize)]
pub struct GetParam {
  pub page: Option<String>
}