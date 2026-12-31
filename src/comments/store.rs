//! Единое ядро jsonb-хранилищ комментариев: `cmtjson` (jsonb-массив) и
//! `dict` (jsonb-словарь, ключ = id комментария). Форма документа различается
//! только способом упаковки/распаковки — вся логика (id = max+1, правка,
//! «мягкое» удаление) общая и выполняется в транзакции с FOR UPDATE,
//! как и в repository.rs для jsonb[].
//!
//! Таблицы с jsonb-колонками — список TABS (по миграциям). Чтобы подключить
//! новую таблицу: добавьте колонку в миграции и имя в список; для поля `name`
//! (username владельца записи) в таблице должна быть колонка username.

use chrono::Utc;
use serde_json::{Map, Value};
use tokio_postgres::Row;

use crate::{
    comments::models::{Cmt, DELETED_MSG, FormJson, FormUpdateCmt, VecCmt},
    common::{PgPool, to_bool},
};

/// Таблицы с колонками `cmtjson`/`dict` (см. migrations).
pub const TABS: [&str; 1] = ["users"];

/// Вид jsonb-хранилища: массив или словарь.
#[derive(Clone, Copy, Debug)]
pub enum Store {
    CmtJson,
    Dict,
}

impl Store {
    /// Имя колонки.
    pub fn column(self) -> &'static str {
        match self {
            Store::CmtJson => "cmtjson",
            Store::Dict => "dict",
        }
    }

    /// Проверка имени таблицы по белому списку.
    pub fn tab_ok(self, tab: &str) -> bool {
        TABS.contains(&tab)
    }
}

/// Общая десериализация jsonb-документа (массив или словарь) в Vec<Cmt>.
/// NULL/неподходящий тип → пустой список.
fn read_store(row: &Row, store: Store) -> Result<Vec<Cmt>, Option<String>> {
    let v: Option<Value> = row
        .try_get(store.column())
        .map_err(|e| Some(e.to_string()))?;
    let items: Vec<Value> = match v {
        Some(Value::Array(a)) => a,
        Some(Value::Object(m)) => m.into_values().collect(),
        _ => vec![],
    };
    items
        .into_iter()
        .map(|x| serde_json::from_value::<Cmt>(x).map_err(|e| Some(e.to_string())))
        .collect()
}

/// Упаковка Vec<Cmt> обратно в документ нужной формы.
fn write_store(list: &[Cmt], store: Store) -> Result<Value, Option<String>> {
    match store {
        Store::CmtJson => serde_json::to_value(list).map_err(|e| Some(e.to_string())),
        Store::Dict => {
            let mut m = Map::new();
            for c in list {
                m.insert(
                    c.id.clone(),
                    serde_json::to_value(c).map_err(|e| Some(e.to_string()))?,
                );
            }
            Ok(Value::Object(m))
        }
    }
}

/// Все комментарии записи `to_id`, новые сверху (как list_cmt_key для jsonb[]).
pub async fn all_cmt(
    pool: PgPool,
    to_id: i32,
    tab: &str,
    store: Store,
) -> Result<Option<VecCmt>, Option<String>> {
    if !store.tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_one(
            &format!("SELECT {} FROM {tab} WHERE id=$1", store.column()),
            &[&to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let mut comments = read_store(&row, store)?;
    comments.sort_by_key(|c| std::cmp::Reverse(c.created_at));
    Ok(Some(VecCmt { comments }))
}

/// Один комментарий записи по id (права проверяет обработчик через can_edit).
pub async fn id_cmt(
    pool: PgPool,
    to_id: i32,
    cid: &str,
    tab: &str,
    store: Store,
) -> Result<Cmt, Option<String>> {
    all_cmt(pool, to_id, tab, store)
        .await?
        .unwrap_or_default()
        .comments
        .into_iter()
        .find(|c| c.id == cid)
        .ok_or_else(|| Some("comment not found".into()))
}

/// Единый сценарий мутации: транзакция + FOR UPDATE, чтение документа,
/// правка списка в Rust, запись документа целиком. Второй аргумент edit —
/// username владельца записи (колонка username заблокированной строки).
async fn mutate(
    pool: PgPool,
    to_id: i32,
    tab: &str,
    store: Store,
    edit: impl FnOnce(&mut Vec<Cmt>, &str) -> Result<(), String>,
) -> Result<u64, Option<String>> {
    if !store.tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let mut pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let tx = pg.transaction().await.map_err(|e| Some(e.to_string()))?;
    let row = tx
        .query_one(
            &format!(
                "SELECT username, {} FROM {tab} WHERE id=$1 FOR UPDATE",
                store.column()
            ),
            &[&to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let owner: String = row.try_get("username").map_err(|e| Some(e.to_string()))?;
    let mut list = read_store(&row, store)?;
    edit(&mut list, &owner).map_err(Some)?;
    let doc = write_store(&list, store)?;
    let r = tx
        .execute(
            &format!("UPDATE {tab} SET {}=$1 WHERE id=$2", store.column()),
            &[&doc, &to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    tx.commit().await.map_err(|e| Some(e.to_string()))?;
    Ok(r)
}

/// Добавить комментарий; id = max(числовой id)+1, хранится строкой.
/// name — username владельца записи (единое правило модели Cmt).
pub async fn creat_cmt(
    pool: PgPool,
    to_id: i32,
    user_id: i32,
    email: String,
    f: FormJson,
    tab: &str,
    store: Store,
) -> Result<u64, Option<String>> {
    mutate(pool, to_id, tab, store, move |list, owner| {
        let next = list
            .iter()
            .filter_map(|c| c.id.parse::<i64>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        list.push(Cmt {
            id: next.to_string(),
            user_id,
            to_id,
            email,
            name: owner.to_string(),
            name_id: 0,
            msg: f.msg,
            completed: false,
            created_at: Utc::now(),
            updated_at: None,
        });
        Ok(())
    })
    .await
}

/// Правка сообщения/статуса; даты — единый формат dt (сериализация Cmt).
pub async fn update_cmt(
    pool: PgPool,
    to_id: i32,
    cid: &str,
    f: FormUpdateCmt,
    tab: &str,
    store: Store,
) -> Result<u64, Option<String>> {
    mutate(pool, to_id, tab, store, move |list, _| {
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
pub async fn del_cmt(
    pool: PgPool,
    to_id: i32,
    cid: &str,
    tab: &str,
    store: Store,
) -> Result<u64, Option<String>> {
    mutate(pool, to_id, tab, store, move |list, _| {
        let c = list
            .iter_mut()
            .find(|c| c.id == cid)
            .ok_or_else(|| "comment not found".to_string())?;
        c.msg = DELETED_MSG.to_string();
        c.updated_at = Some(Utc::now());
        Ok(())
    })
    .await
}