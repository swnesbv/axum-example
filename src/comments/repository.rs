//! Единая правка/удаление комментариев в массиве `comments` (jsonb[]) для ВСЕХ
//! таблиц. Ключ записи — Key (username или числовой id), таблица — параметр.
//! Обе операции — в транзакции с FOR UPDATE, чтобы позиция элемента
//! не «уплыла» между чтением и записью.

use chrono::Utc;
use tokio_postgres::types::ToSql;

use crate::{
    comments::models::{Cmt, FormUpdateCmt},
    comments::views::{Key, read_comments_pub, tab_ok},
    common::{PgPool, to_bool},
};

/// Удалить комментарий `cid` у записи `key` в таблице `tab`.
pub async fn cmt_del(
    pool: PgPool,
    key: Key<'_>,
    cid: &str,
    tab: &str,
) -> Result<u64, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let mut pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let tx = pg.transaction().await.map_err(|e| Some(e.to_string()))?;
    let row = tx
        .query_one(
            &format!(
                "SELECT comments FROM {tab} WHERE {} FOR UPDATE",
                key.clause(1)
            ),
            &[key.param()],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let list = read_comments_pub(&row)?;
    let pos = list
        .iter()
        .position(|c| c.id == cid)
        .ok_or_else(|| Some("comment not found".to_string()))?;
    let idx = (pos + 1) as i32;
    let params: [&(dyn ToSql + Sync); 2] = [&idx, key.param()];
    let r = tx
        .execute(
            &format!(
                "UPDATE {tab} SET comments=ARRAY_REMOVE(comments, comments[$1]) WHERE {}",
                key.clause(2)
            ),
            &params,
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    tx.commit().await.map_err(|e| Some(e.to_string()))?;
    Ok(r)
}

/// Заменить текст/статус комментария `cid` у записи `key` в таблице `tab`.
pub async fn replace_cms(
    pool: PgPool,
    key: Key<'_>,
    cid: &str,
    f: FormUpdateCmt,
    tab: &str,
) -> Result<u64, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let mut pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let tx = pg.transaction().await.map_err(|e| Some(e.to_string()))?;
    let row = tx
        .query_one(
            &format!(
                "SELECT comments FROM {tab} WHERE {} FOR UPDATE",
                key.clause(1)
            ),
            &[key.param()],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let list = read_comments_pub(&row)?;
    let pos = list
        .iter()
        .position(|c| c.id == cid)
        .ok_or_else(|| Some("comment not found".to_string()))?;
    let old = &list[pos];
    let completed = to_bool(f.completed.as_deref().unwrap_or("false")).unwrap_or(false);
    let a = Cmt {
        id: old.id.clone(),
        user_id: old.user_id,
        to_id: old.to_id,
        email: old.email.clone(),
        name: old.name.clone(),
        name_id: old.name_id,
        msg: f.msg.unwrap_or_else(|| old.msg.clone()),
        completed,
        created_at: old.created_at,
        updated_at: Some(Utc::now()),
    };
    let re_val = serde_json::to_value(a).map_err(|e| Some(e.to_string()))?;
    let idx = (pos + 1) as i32;
    let params: [&(dyn ToSql + Sync); 3] = [&idx, &re_val, key.param()];
    let r = tx
        .execute(
            &format!(
                "UPDATE {tab} SET comments=ARRAY_REPLACE(comments, comments[$1], $2) WHERE {}",
                key.clause(3)
            ),
            &params,
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    tx.commit().await.map_err(|e| Some(e.to_string()))?;
    Ok(r)
}