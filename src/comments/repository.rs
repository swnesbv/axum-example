//! Единая запись комментариев в колонку `comments` (JSONB) для всех таблиц.
//! Любая мутация — транзакция + FOR UPDATE: документ читается, правится в Rust
//! и записывается целиком, поэтому параллельные запросы не теряют комментарии.

use chrono::Utc;

use crate::{
    comments::models::{Cmt, DELETED_MSG, FormCmt, FormCmtUpdate},
    comments::views::{Key, read_comments, tab_ok, write_comments},
    common::{PgPool, to_bool},
};

/// Общий сценарий мутации: блокировка строки → чтение → правка → запись.
/// Второй аргумент замыкания — числовой id заблокированной записи (`to_id`).
async fn mutate(
    pool: PgPool,
    tab: &str,
    key: Key<'_>,
    edit: impl FnOnce(&mut Vec<Cmt>, i32) -> Result<(), String>,
) -> Result<u64, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let mut pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let tx = pg.transaction().await.map_err(|e| Some(e.to_string()))?;
    let row = tx
        .query_opt(
            &format!(
                "SELECT id, comments FROM {tab} WHERE {} FOR UPDATE",
                key.clause(1)
            ),
            &[key.param()],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let row = row.ok_or_else(|| Some("record not found".to_string()))?;
    let to_id: i32 = row.try_get("id").map_err(|e| Some(e.to_string()))?;
    let mut list = read_comments(&row)?;
    edit(&mut list, to_id).map_err(Some)?;
    let doc = write_comments(&list)?;
    let n = tx
        .execute(
            &format!("UPDATE {tab} SET comments=$1 WHERE {}", key.clause(2)),
            &[&doc, key.param()],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    tx.commit().await.map_err(|e| Some(e.to_string()))?;
    Ok(n)
}

/// Новый id комментария: max(числовой id)+1, хранится строкой; коллизий нет.
fn next_id(list: &[Cmt]) -> String {
    let mut n = list
        .iter()
        .filter_map(|c| c.id.parse::<i64>().ok())
        .max()
        .unwrap_or(0)
        + 1;
    while list.iter().any(|c| c.id == n.to_string()) {
        n += 1;
    }
    n.to_string()
}

/// Добавить комментарий к записи `key` таблицы `tab`.
pub async fn insert_cmt(
    pool: PgPool,
    tab: &str,
    key: Key<'_>,
    user_id: i32,
    email: String,
    f: FormCmt,
) -> Result<u64, Option<String>> {
    let name = match key {
        Key::Name(n) => n.to_string(),
        Key::Id(_) => String::new(),
    };
    mutate(pool, tab, key, move |list, to_id| {
        list.push(Cmt {
            id: next_id(list),
            user_id,
            to_id,
            email,
            name,
            msg: f.msg,
            completed: false,
            created_at: Utc::now(),
            updated_at: None,
        });
        Ok(())
    })
    .await
}

/// Правка сообщения/статуса комментария (права проверяет обработчик).
pub async fn update_cmt(
    pool: PgPool,
    tab: &str,
    key: Key<'_>,
    cid: &str,
    f: FormCmtUpdate,
) -> Result<u64, Option<String>> {
    let cid = cid.to_string();
    mutate(pool, tab, key, move |list, _| {
        let c = list
            .iter_mut()
            .find(|c| c.id == cid)
            .ok_or_else(|| "comment not found".to_string())?;
        if let Some(msg) = f.msg {
            c.msg = msg;
        }
        c.completed = to_bool(f.completed.as_deref().unwrap_or("false")).unwrap_or(false);
        c.updated_at = Some(Utc::now());
        Ok(())
    })
    .await
}

/// «Мягкое» удаление: сообщение заменяется на DELETED_MSG, запись остаётся.
/// Нужно физическое удаление — замените тело замыкания на
/// `list.retain(|c| c.id != cid); Ok(())`.
pub async fn del_cmt(
    pool: PgPool,
    tab: &str,
    key: Key<'_>,
    cid: &str,
) -> Result<u64, Option<String>> {
    let cid = cid.to_string();
    mutate(pool, tab, key, move |list, _| {
        let c = list
            .iter_mut()
            .find(|c| c.id == cid)
            .ok_or_else(|| "comment not found".to_string())?;
        c.msg = DELETED_MSG.to_string();
        c.completed = false;
        c.updated_at = Some(Utc::now());
        Ok(())
    })
    .await
}
