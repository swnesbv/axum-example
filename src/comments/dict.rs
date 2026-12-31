//! Хранилище `dict` (jsonb-словарь: ключ = id комментария). Таблица — параметр;
//! какие таблицы имеют колонку `dict`, определяет список ниже (по миграциям).
//! Зеркало cmtjson.rs: тот же порядок функций, параметров и сообщений.

use chrono::Utc;
use serde_json::{Value, json};

use crate::{
    comments::models::{DELETED_MSG, FormJson, FormUpdateCmt, JsCmt},
    common::{PgPool, to_bool},
    util::dt,
};

pub const TABS: [&str; 2] = [
    "users",
    "schedule"
];
pub fn tab_ok(tab: &str) -> bool {
    TABS.contains(&tab)
}



pub async fn all_cmt(pool: PgPool, to_id: i32, tab: &str) -> Result<Option<Value>, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_one(
            &format!("SELECT COALESCE(comments,'{{}}'::jsonb) FROM {tab} WHERE id=$1"),
            &[&to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let r: Value = row.get(0);
    Ok(Some(if r.is_object() { r } else { json!({}) }))
}
pub async fn all_cmt_dict(pool: PgPool, to_id: i32, tab: &str) -> Result<Option<Value>, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_one(
            &format!("SELECT COALESCE(dict,'{{}}'::jsonb) FROM {tab} WHERE id=$1"),
            &[&to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let r: Value = row.get(0);
    Ok(Some(if r.is_object() { r } else { json!({}) }))
}


/// Один комментарий записи `to_id`, принадлежащий пользователю `user_id`.
pub async fn id_cmt(
    pool: PgPool,
    to_id: i32,
    user_id: i32,
    cid: i32,
    tab: &str,
) -> Result<JsCmt, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let x = format!(
        r#"SELECT jsonb_path_query(dict,format('$."%s" ? (@.user_id == %s && @.id == %s)', $1::text, $2::int, $3::int)::jsonpath) FROM {tab} WHERE id=$4"#
    );
    let row = pg
        .query_one(&x, &[&cid.to_string(), &user_id, &cid, &to_id])
        .await
        .map_err(|e| Some(e.to_string()))?;
    let v: Value = row.get(0);
    serde_json::from_value::<JsCmt>(v).map_err(|e| Some(e.to_string()))
}

/// Добавить комментарий; ключ и id = max(ключ)+1. Транзакция + FOR UPDATE.
pub async fn creat_cmt(
    pool: PgPool,
    to_id: i32,
    user_id: i32,
    email: String,
    name: String,
    f: FormJson,
    tab: &str,
) -> Result<u64, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let mut pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let tx = pg.transaction().await.map_err(|e| Some(e.to_string()))?;
    let row = tx
        .query_one(
            &format!("SELECT COALESCE(comments,'{{}}'::jsonb) FROM {tab} WHERE id=$1 FOR UPDATE"),
            &[&to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let dict: Value = row.get(0);
    let next = dict
        .as_object()
        .map(|m| m.keys().filter_map(|k| k.parse::<i32>().ok()).max().unwrap_or(0) + 1)
        .unwrap_or(1);
    let cmt = JsCmt {
        id: next,
        to_id,
        user_id,
        tab_id: to_id,
        email,
        name,
        msg: f.msg,
        completed: false,
        created_at: Utc::now(),
        updated_at: None,
    };
    let val = json!({ next.to_string(): cmt });
    let r = tx
        .execute(
            &format!("UPDATE {tab} SET comments=COALESCE(comments,'{{}}'::jsonb) || $1 WHERE id=$2"),
            &[&val, &to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    tx.commit().await.map_err(|e| Some(e.to_string()))?;
    Ok(r)
}


/// Добавить комментарий; ключ и id = max(ключ)+1. Транзакция + FOR UPDATE.
pub async fn creat_cmt_dict(
    pool: PgPool,
    to_id: i32,
    user_id: i32,
    email: String,
    name: String,
    f: FormJson,
    tab: &str,
) -> Result<u64, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let mut pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let tx = pg.transaction().await.map_err(|e| Some(e.to_string()))?;
    let row = tx
        .query_one(
            &format!("SELECT COALESCE(dict,'{{}}'::jsonb) FROM {tab} WHERE id=$1 FOR UPDATE"),
            &[&to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let dict: Value = row.get(0);
    let next = dict
        .as_object()
        .map(|m| m.keys().filter_map(|k| k.parse::<i32>().ok()).max().unwrap_or(0) + 1)
        .unwrap_or(1);
    let cmt = JsCmt {
        id: next,
        to_id,
        user_id,
        tab_id: to_id,
        email,
        name,
        msg: f.msg,
        completed: false,
        created_at: Utc::now(),
        updated_at: None,
    };
    let val = json!({ next.to_string(): cmt });
    let r = tx
        .execute(
            &format!("UPDATE {tab} SET dict=COALESCE(dict,'{{}}'::jsonb) || $1 WHERE id=$2"),
            &[&val, &to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    tx.commit().await.map_err(|e| Some(e.to_string()))?;
    Ok(r)
}

/// Правка сообщения/статуса; updated_at — строкой в формате dt::FORMAT
/// (раньше писался epoch-числом, что ломало десериализацию JsCmt).
pub async fn update_cmt(
    pool: PgPool,
    to_id: i32,
    user_id: i32,
    cid: i32,
    f: FormUpdateCmt,
    tab: &str,
) -> Result<u64, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let completed = to_bool(f.completed.as_deref().unwrap_or("false")).unwrap_or(false);
    let now = Utc::now().format(dt::FORMAT).to_string();
    let x = format!(
        "UPDATE {tab} SET dict=JSONB_SET(JSONB_SET(JSONB_SET(dict, ARRAY[$1::text,'msg'], to_jsonb(COALESCE($2::text, dict[$1::text]->>'msg')), false), ARRAY[$1::text,'completed'], to_jsonb($3::bool), false), ARRAY[$1::text,'updated_at'], to_jsonb($4::text), false) WHERE id=$5 AND (dict[$1::text]->>'user_id')::int = $6"
    );
    pg.execute(
        &x,
        &[&cid.to_string(), &f.msg, &completed, &now, &to_id, &user_id],
    )
    .await
    .map_err(|e| Some(e.to_string()))
}

/// «Мягкое» удаление: сообщение заменяется на DELETED_MSG, запись остаётся.
pub async fn del_cmt(
    pool: PgPool,
    to_id: i32,
    user_id: i32,
    cid: i32,
    tab: &str,
) -> Result<u64, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let now = Utc::now().format(dt::FORMAT).to_string();
    let x = format!(
        "UPDATE {tab} SET dict=JSONB_SET(JSONB_SET(dict, ARRAY[$1::text,'msg'], to_jsonb($2::text), false), ARRAY[$1::text,'updated_at'], to_jsonb($3::text), false) WHERE id=$4 AND (dict[$1::text]->>'user_id')::int = $5"
    );
    pg.execute(
        &x,
        &[&cid.to_string(), &DELETED_MSG, &now, &to_id, &user_id],
    )
    .await
    .map_err(|e| Some(e.to_string()))
}