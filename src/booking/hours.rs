use crate::{booking::models::CheckListPrH, common::PgPool};
use chrono::NaiveDateTime;

const COLS: &str = "id, user_id, title, description, st_hour, en_hour, s_hours, e_hours, hours, completed, created_at, updated_at";
const FREE: &str = "NOT EXISTS (SELECT 1 FROM unnest(COALESCE(s_hours,'{}'::timestamp[]), COALESCE(e_hours,'{}'::timestamp[])) AS t(s,e) WHERE tsrange(t.s,t.e,'[)') && tsrange($1,$2,'[)'))";

fn map(i: &tokio_postgres::Row) -> CheckListPrH {
    CheckListPrH {
        id: i.get("id"),
        user_id: i.get("user_id"),
        title: i.get("title"),
        description: i.get("description"),
        st_hour: i.get("st_hour"),
        en_hour: i.get("en_hour"),
        s_hours: i.get("s_hours"),
        e_hours: i.get("e_hours"),
        hours: i.get("hours"),
        completed: i.get("completed"),
        created_at: i.get("created_at"),
        updated_at: i.get("updated_at"),
    }
}

pub async fn check_period_hours(
    pool: PgPool,
    start: Option<NaiveDateTime>,
    end: Option<NaiveDateTime>,
    prv_id: i32,
) -> Result<bool, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg.query_one(
        &format!("SELECT EXISTS(SELECT 1 FROM provision_h WHERE id=$3 AND completed=true AND st_hour <= $1 AND en_hour >= $2 AND {FREE})"),
        &[&start, &end, &prv_id],
    ).await.map_err(|e| Some(e.to_string()))?;
    Ok(row.get::<_, bool>(0))
}
pub async fn check_prh_list(
    pool: PgPool,
    start: Option<NaiveDateTime>,
    end: Option<NaiveDateTime>,
) -> Result<Option<Vec<CheckListPrH>>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg.query(
        &format!("SELECT {COLS} FROM provision_h WHERE completed=true AND st_hour <= $1 AND en_hour >= $2 AND {FREE} ORDER BY id"),
        &[&start, &end],
    ).await.map_err(|e| Some(e.to_string()))?;
    Ok(Some(rows.iter().map(map).collect()))
}
pub async fn check_prh_start(
    pool: PgPool,
    start: Option<NaiveDateTime>,
) -> Result<Option<Vec<CheckListPrH>>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg.query(&format!("SELECT {COLS} FROM provision_h WHERE completed=true AND st_hour <= $1 AND en_hour >= $1 AND NOT EXISTS (SELECT 1 FROM unnest(COALESCE(s_hours,'{{}}'::timestamp[]), COALESCE(e_hours,'{{}}'::timestamp[])) AS t(s,e) WHERE $1 >= t.s AND $1 < t.e) ORDER BY id"), &[&start])
        .await.map_err(|e| Some(e.to_string()))?;
    Ok(Some(rows.iter().map(map).collect()))
}
pub async fn check_prh_end(
    pool: PgPool,
    end: Option<NaiveDateTime>,
) -> Result<Option<Vec<CheckListPrH>>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg.query(&format!("SELECT {COLS} FROM provision_h WHERE completed=true AND st_hour <= $1 AND en_hour >= $1 AND NOT EXISTS (SELECT 1 FROM unnest(COALESCE(s_hours,'{{}}'::timestamp[]), COALESCE(e_hours,'{{}}'::timestamp[])) AS t(s,e) WHERE $1 >= t.s AND $1 < t.e) ORDER BY id"), &[&end])
        .await.map_err(|e| Some(e.to_string()))?;
    Ok(Some(rows.iter().map(map).collect()))
}
