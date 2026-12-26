use crate::{
    comments::models::{FormJson, FormUpdateCmt, JsCmt, JsVecCmt},
    common::PgPool,
};
use chrono::Utc;
use serde_json::Value;

fn tab_ok(tab: &str) -> bool {
    matches!(tab, "users")
}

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
            &format!("SELECT cmtjson FROM {tab} WHERE id=$1;"),
            &[&to_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let v: Option<Value> = row.get("cmtjson");
    let comments = match v {
        Some(Value::Array(a)) => a
            .into_iter()
            .map(|x| serde_json::from_value::<JsCmt>(x).map_err(|e| Some(e.to_string())))
            .collect::<Result<Vec<_>, _>>()?,
        _ => vec![],
    };
    Ok(Some(JsVecCmt { comments }))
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
        "SELECT jsonb_path_query(cmtjson,format('$[*] ? (@.user_id == %s && @.id == %s)', $1::int, $2::int)::jsonpath) FROM {tab} WHERE id=$3;"
    );
    let row = pg
        .query_one(&x, &[&user_id, &cid, &to_id])
        .await
        .map_err(|e| Some(e.to_string()))?;
    let v: Value = row.get(0);
    Ok(Some(
        serde_json::from_value::<JsCmt>(v).map_err(|e| Some(e.to_string()))?,
    ))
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
    // FIX: транзакция + FOR UPDATE; COALESCE от NULL; append через || (без гонки id)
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
    let len = arr.as_array().map(|a| a.len()).unwrap_or(0) as i32;
    let cmt = JsCmt {
        id: len + 1,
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
    // FIX: COALESCE msg (иначе NULL обнулял весь cmtjson); проверка id+user_id
    let x = format!(
        "UPDATE {tab} SET cmtjson=JSONB_SET(cmtjson, ARRAY[$1::text,'msg'], to_jsonb(COALESCE($2::text, cmtjson[$4::int]->>'msg')), false) WHERE id=$3 AND cmtjson[$4::int] @> $5::jsonb;"
    );
    let check = serde_json::json!({"user_id": user_id, "id": cid});
    pg.execute(&x, &[&index.to_string(), &f.msg, &to_id, &index, &check])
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
    let index = cid - 1;
    let x = format!(
        "UPDATE {tab} SET cmtjson=JSONB_SET(cmtjson, ARRAY[$1::text,'msg'], to_jsonb($2::text), false) WHERE id=$3 AND cmtjson[$4::int] @> $5::jsonb;"
    );
    let check = serde_json::json!({"user_id": user_id, "id": cid});
    pg.execute(
        &x,
        &[
            &index.to_string(),
            &"deleted comment",
            &to_id,
            &index,
            &check,
        ],
    )
    .await
    .map_err(|e| Some(e.to_string()))
}
