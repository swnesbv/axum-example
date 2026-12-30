//! Хранилище `cmtjson` (jsonb-массив). Таблица — параметр; какие таблицы
//! имеют колонку `cmtjson`, определяет список ниже (по миграциям).
//! Единый стиль с dict.rs: одинаковый порядок функций, параметров и сообщений.

use chrono::Utc;
use serde_json::Value;

use crate::{
    comments::models::{DELETED_MSG, FormJson, FormUpdateCmt, JsCmt, JsVecCmt},
    common::{PgPool, to_bool},
    util::dt,
};

/// Таблицы с колонкой `cmtjson` (см. migrations). Чтобы подключить новую
/// таблицу: добавьте колонку в миграции и имя в этот список —
/// обработчики уже универсальны и заработают без изменений.
pub fn tab_ok(tab: &str) -> bool {
    matches!(tab, "users")
}

/// Все комментарии записи `to_id`.
pub async fn all_cmt(
    pool: PgPool,
    to_id: i32,
    tab: &str,
) -> Result<Option<JsVecCmt>, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_one(
            &format!("SELECT COALESCE(cmtjson,'[]'::jsonb) FROM {tab} WHERE id=$1"),
            &[&to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let v: Value = row.get(0);
    let comments = match v {
        Value::Array(a) => a
            .into_iter()
            .map(|x| serde_json::from_value::<JsCmt>(x).map_err(|e| Some(e.to_string())))
            .collect::<Result<Vec<_>, _>>()?,
        _ => vec![],
    };
    Ok(Some(JsVecCmt { comments }))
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
        "SELECT jsonb_path_query(cmtjson,format('$[*] ? (@.user_id == %s && @.id == %s)', $1::int, $2::int)::jsonpath) FROM {tab} WHERE id=$3"
    );
    let row = pg
        .query_one(&x, &[&user_id, &cid, &to_id])
        .await
        .map_err(|e| Some(e.to_string()))?;
    let v: Value = row.get(0);
    serde_json::from_value::<JsCmt>(v).map_err(|e| Some(e.to_string()))
}

/// Добавить комментарий; id = max(id)+1. Транзакция + FOR UPDATE — без гонки id.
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
            &format!("SELECT COALESCE(cmtjson,'[]'::jsonb) FROM {tab} WHERE id=$1 FOR UPDATE"),
            &[&to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let arr: Value = row.get(0);
    let next = arr
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.get("id").and_then(Value::as_i64))
                .max()
                .unwrap_or(0)
                + 1
        })
        .unwrap_or(1) as i32;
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
    let val = serde_json::to_value(cmt).map_err(|e| Some(e.to_string()))?;
    let r = tx
        .execute(
            &format!(
                "UPDATE {tab} SET cmtjson=COALESCE(cmtjson,'[]'::jsonb) || $1::jsonb WHERE id=$2"
            ),
            &[&val, &to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    tx.commit().await.map_err(|e| Some(e.to_string()))?;
    Ok(r)
}

/// Правка сообщения/статуса; updated_at — строкой в формате dt::FORMAT.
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
    let index = cid - 1;
    let completed = to_bool(f.completed.as_deref().unwrap_or("false")).unwrap_or(false);
    let now = Utc::now().format(dt::FORMAT).to_string();
    let check = serde_json::json!({"user_id": user_id, "id": cid});
    let x = format!(
        "UPDATE {tab} SET cmtjson=JSONB_SET(JSONB_SET(JSONB_SET(cmtjson, ARRAY[$1::text,'msg'], to_jsonb(COALESCE($2::text, cmtjson[$6::int]->>'msg')), false), ARRAY[$1::text,'completed'], to_jsonb($3::bool), false), ARRAY[$1::text,'updated_at'], to_jsonb($4::text), false) WHERE id=$5 AND cmtjson[$6::int] @> $7::jsonb"
    );
    pg.execute(
        &x,
        &[&index.to_string(), &f.msg, &completed, &now, &to_id, &index, &check],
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
    let index = cid - 1;
    let now = Utc::now().format(dt::FORMAT).to_string();
    let check = serde_json::json!({"user_id": user_id, "id": cid});
    let x = format!(
        "UPDATE {tab} SET cmtjson=JSONB_SET(JSONB_SET(cmtjson, ARRAY[$1::text,'msg'], to_jsonb($2::text), false), ARRAY[$1::text,'updated_at'], to_jsonb($3::text), false) WHERE id=$4 AND cmtjson[$5::int] @> $6::jsonb"
    );
    pg.execute(
        &x,
        &[&index.to_string(), &DELETED_MSG, &now, &to_id, &index, &check],
    )
    .await
    .map_err(|e| Some(e.to_string()))
}