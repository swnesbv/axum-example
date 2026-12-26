use crate::{
    comments::models::{FormJson, FormUpdateCmt, JsCmt},
    common::PgPool,
};
use chrono::Utc;
use serde_json::{Value, json};

fn tab_ok(tab: &str) -> bool {
    matches!(tab, "users" | "schedule")
}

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
    // FIX: транзакция + FOR UPDATE; id = max ключ + 1 (вместо ARRAY_UPPER → коллизии при гонке)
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
        .map(|m| {
            m.keys()
                .filter_map(|k| k.parse::<i32>().ok())
                .max()
                .unwrap_or(-1)
                + 1
        })
        .unwrap_or(0);
    let cmt = json!({ next.to_string(): JsCmt { id: next, to_id, user_id, tab_id: to_id, email, name, msg: f.msg, completed: false, created_at: Utc::now(), updated_at: None } });
    let r = tx
        .execute(
            &format!("UPDATE {tab} SET dict=COALESCE(dict,'{{}}'::jsonb) || $1 WHERE id=$2"),
            &[&cmt, &to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    tx.commit().await.map_err(|e| Some(e.to_string()))?;
    Ok(r)
}

pub async fn all_cmt(pool: PgPool, to_id: i32, tab: &str) -> Result<Option<Value>, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_one(&format!("SELECT dict FROM {tab} WHERE id=$1;"), &[&to_id])
        .await
        .map_err(|e| Some(e.to_string()))?;
    let r: Value = row.get("dict");
    // FIX: убран r.items().unwrap() (бесполезный вызов + паника на не-объекте)
    Ok(Some(r))
}

pub async fn id_cmt(
    pool: PgPool,
    to_id: i32,
    user_id: i32,
    cid: i32,
    tab: &str,
) -> Result<Option<JsCmt>, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let x = format!(
        r#"SELECT jsonb_path_query(dict,format('$."%s" ? (@.user_id == %s && @.id == %s)', $1::text, $2::int, $3::int)::jsonpath) FROM {tab} WHERE id=$4;"#
    );
    let row = pg
        .query_one(&x, &[&cid.to_string(), &user_id, &cid, &to_id])
        .await
        .map_err(|e| Some(e.to_string()))?;
    let v: Value = row.get(0);
    let r = serde_json::from_value::<JsCmt>(v).map_err(|e| Some(e.to_string()))?;
    Ok(Some(r))
}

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
    // updated_at — epoch-секунды: JsCmt.updated_at uses ts_seconds_option
    let x = format!(
        "UPDATE {tab} SET dict=JSONB_SET(JSONB_SET(dict, ARRAY[$1::text,'msg'], to_jsonb(COALESCE($2::text, dict[$1::text]->>'msg')), false), ARRAY[$1::text,'updated_at'], to_jsonb(extract(epoch from now())::bigint), false) WHERE id=$3 AND (dict[$1::text]->>'user_id')::int = $4;"
    );
    pg.execute(&x, &[&cid.to_string(), &f.msg, &to_id, &user_id])
        .await
        .map_err(|e| Some(e.to_string()))
}

pub async fn del_cmt(
    pool: PgPool,
    cid: i32,
    user_id: i32,
    to_id: i32,
    tab: &str,
) -> Result<u64, Option<String>> {
    if !tab_ok(tab) {
        return Err(Some("bad table".into()));
    }
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let x = format!(
        "UPDATE {tab} SET dict=JSONB_SET(JSONB_SET(dict, ARRAY[$1::text,'msg'], to_jsonb($2::text), false), ARRAY[$1::text,'updated_at'], to_jsonb(extract(epoch from now())::bigint), false) WHERE id=$3 AND (dict[$1::text]->>'user_id')::int = $4;"
    );
    pg.execute(
        &x,
        &[&cid.to_string(), &"deleted comment", &to_id, &user_id],
    )
    .await
    .map_err(|e| Some(e.to_string()))
}
