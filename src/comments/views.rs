use chrono::Utc;
use rand::distr::{Alphanumeric, SampleString};
use serde_json::Value;
use tokio_postgres::Row;

use crate::{
    comments::models::{Cmt, FormComment, VecCmt},
    common::PgPool,
};

pub fn tab_ok(tab: &str) -> bool {
    matches!(
        tab,
        "users"
            | "article"
            | "products"
            | "purchases"
            | "provision_d"
            | "provision_h"
            | "booking"
            | "schedule"
            | "recording"
            | "groups"
            | "subscriptions"
    )
}

pub fn read_comments_pub(row: &Row) -> Result<Vec<Cmt>, Option<String>> {
    let v: Option<Vec<Value>> = row.try_get("comments").map_err(|e| Some(e.to_string()))?;
    match v {
        Some(a) => a
            .into_iter()
            .map(|x| serde_json::from_value::<Cmt>(x).map_err(|e| Some(e.to_string())))
            .collect(),
        None => Ok(vec![]),
    }
}

pub async fn id_cmt(pool: PgPool, name: &str, cid: &str, tab: &str) -> Result<Cmt, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_one(
            &format!("SELECT comments FROM {tab} WHERE username=$1;"),
            &[&name],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    read_comments_pub(&row)?
        .into_iter()
        .find(|c| c.id == cid)
        .ok_or_else(|| Some("comment not found".into()))
}

pub async fn arrayposition(
    pool: PgPool,
    name: &str,
    cid: &str,
    tab: &str,
) -> Result<usize, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_one(
            &format!("SELECT comments FROM {tab} WHERE username=$1;"),
            &[&name],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    read_comments_pub(&row)?
        .iter()
        .position(|c| c.id == cid)
        .map(|p| p + 1)
        .ok_or_else(|| Some("comment not found".into()))
}

pub async fn len_cmt(pool: PgPool, name: &str, tab: &str) -> Result<i32, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_one(
            &format!("SELECT comments FROM {tab} WHERE username=$1;"),
            &[&name],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(read_comments_pub(&row)?.len() as i32)
}

pub async fn insert_comment(
    pool: PgPool,
    user: i32,
    email: String,
    name: String,
    f: FormComment,
    tab: &str,
) -> Result<u64, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let v = Cmt {
        id: Alphanumeric.sample_string(&mut rand::rng(), 6),
        user_id: user,
        tab_id: f.to_id.unwrap_or_default(),
        email,
        name,
        msg: f.comment.unwrap_or_default(),
        completed: false,
        created_at: Utc::now(),
        updated_at: None,
    };
    let cmt = serde_json::to_value(v).map_err(|e| Some(e.to_string()))?;
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    pg.execute(
        &format!("UPDATE {tab} SET comments=ARRAY_APPEND(comments, $1) WHERE id=$2"),
        &[&cmt, &f.to_id],
    )
    .await
    .map_err(|e| Some(e.to_string()))
}

pub async fn list_cmt(
    pool: PgPool,
    number: i32,
    tab: &str,
) -> Result<Option<VecCmt>, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_one(
            &format!("SELECT comments FROM {tab} WHERE id=$1;"),
            &[&number],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let mut comments = read_comments_pub(&row)?;
    comments.sort_by(|a, b| b.cmp(a));
    Ok(Some(VecCmt { comments }))
}

pub async fn i_comments(
    pool: PgPool,
    name: &str,
    tab: &str,
) -> Result<Option<VecCmt>, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_one(
            &format!("SELECT comments FROM {tab} WHERE username=$1;"),
            &[&name],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let mut comments = read_comments_pub(&row)?;
    comments.sort_by(|a, b| b.cmp(a));
    Ok(Some(VecCmt { comments }))
}

impl FormComment {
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
