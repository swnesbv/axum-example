use crate::{
    comments::models_id::{Cmt, FormUpdateCmt},
    comments::views_id::{read_comments_pub, tab_ok},
    common::{PgPool, to_bool},
};
use chrono::Utc;

pub async fn cmt_del(
    pool: PgPool,
    name_id: &i32,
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
            &format!("SELECT comments FROM {tab} WHERE username=$1 FOR UPDATE"),
            &[&name_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let list = read_comments_pub(&row)?;
    let index = list
        .iter()
        .position(|c| c.id == cid)
        .map(|p| p + 1)
        .ok_or_else(|| Some("comment not found".to_string()))?;
    let r = tx
        .execute(
            &format!(
                "UPDATE {tab} SET comments=ARRAY_REMOVE(comments, comments[$1]) WHERE username=$2"
            ),
            &[&(index as i32), &name_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    tx.commit().await.map_err(|e| Some(e.to_string()))?;
    Ok(r)
}

pub async fn replace_cms(
    pool: PgPool,
    name_id: &i32,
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
            &format!("SELECT comments FROM {tab} WHERE username=$1 FOR UPDATE"),
            &[&name_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let list = read_comments_pub(&row)?;
    let pos = list
        .iter()
        .position(|c| c.id == cid)
        .ok_or_else(|| Some("comment not found".to_string()))?;
    let old = &list[pos];
    let cpt = to_bool(f.completed.as_deref().unwrap_or("false")).unwrap_or(false);
    let a = Cmt {
        id: old.id.clone(),
        user_id: old.user_id,
        tab_id: old.tab_id,
        email: old.email.clone(),
        name_id: old.name_id,
        msg: f.msg.unwrap_or_else(|| old.msg.clone()),
        completed: cpt,
        created_at: old.created_at,
        updated_at: Some(Utc::now()),
    };
    let re_val = serde_json::to_value(a).map_err(|e| Some(e.to_string()))?;
    let r = tx.execute(&format!("UPDATE {tab} SET comments=ARRAY_REPLACE(comments, comments[$1], $2) WHERE username=$3"), &[&((pos + 1) as i32), &re_val, &name_id]).await.map_err(|e| Some(e.to_string()))?;
    tx.commit().await.map_err(|e| Some(e.to_string()))?;
    Ok(r)
}
