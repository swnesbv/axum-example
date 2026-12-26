use crate::{
    common::PgPool,
    provision::models::{BkgPrH, UpPrH},
};

pub async fn one_update_prh(
    pool: PgPool,
    number: i32,
    user_id: i32,
) -> Result<UpPrH, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let i = pg.query_one(
        "SELECT title, description, st_hour, en_hour, completed FROM provision_h WHERE id=$1 AND user_id=$2",
        &[&number, &user_id],
    ).await.map_err(|e| Some(e.to_string()))?;
    Ok(UpPrH {
        title: i.get("title"),
        description: i.get("description"),
        st_hour: i.get("st_hour"),
        en_hour: i.get("en_hour"),
        completed: i.get("completed"),
    })
}
pub async fn post_update_prh(
    pool: PgPool,
    p: UpPrH,
    number: i32,
    user_id: i32,
) -> Result<u64, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    pg.execute(
        "UPDATE provision_h SET title=$2, description=$3, st_hour=$4, en_hour=$5, completed=$6, updated_at=now() WHERE id=$1 AND user_id=$7",
        &[&number, &p.title, &p.description, &p.st_hour, &p.en_hour, &p.completed, &user_id],
    ).await.map_err(|e| Some(e.to_string()))
}
pub async fn del_prh(pool: PgPool, id: i32, user_id: i32) -> Result<u64, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    pg.execute(
        "DELETE FROM provision_h WHERE id=$1 AND user_id=$2",
        &[&id, &user_id],
    )
    .await
    .map_err(|e| Some(e.to_string()))
}
pub async fn creat_bkg_hours(pool: PgPool, b: BkgPrH) -> Result<u64, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    pg.execute(
        "INSERT INTO booking (user_id, provision_h_id, title, description, st_hour, en_hour, created_at) VALUES ($1,$2,$3,$4,$5,$6,now())",
        &[&b.user_id, &b.provision_h_id, &b.title, &b.description, &b.st_hour, &b.en_hour],
    ).await.map_err(|e| Some(e.to_string()))
}
