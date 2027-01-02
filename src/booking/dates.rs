use crate::{booking::models::CheckListPrD, common::PgPool};
use chrono::NaiveDate;

const COLS: &str = "id, user_id, title, description, st_date, en_date, s_dates, e_dates, dates, completed, created_at, updated_at";

/// Пересечение проверяется по ВСЕМ сохранённым интервалам (s_dates/e_dates),
/// а не только по их концам.
const FREE: &str = "NOT EXISTS (SELECT 1 FROM unnest(COALESCE(s_dates,'{}'::date[]), COALESCE(e_dates,'{}'::date[])) AS t(s,e) WHERE daterange(t.s,t.e,'[]') && daterange($1,$2,'[]'))";

fn map(i: &tokio_postgres::Row) -> CheckListPrD {
    CheckListPrD {
        id: i.get("id"),
        user_id: i.get("user_id"),
        title: i.get("title"),
        description: i.get("description"),
        st_date: i.get("st_date"),
        en_date: i.get("en_date"),
        s_dates: i.get("s_dates"),
        e_dates: i.get("e_dates"),
        dates: i.get("dates"),
        completed: i.get("completed"),
        created_at: i.get("created_at"),
        updated_at: i.get("updated_at"),
    }
}

pub async fn check_period_days(
    pool: PgPool,
    start: Option<NaiveDate>,
    end: Option<NaiveDate>,
    prv_id: i32,
) -> Result<bool, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg.query_one(
        &format!("SELECT EXISTS(SELECT 1 FROM provision_d WHERE id=$3 AND completed=true AND st_date <= $1 AND en_date >= $2 AND {FREE})"),
        &[&start, &end, &prv_id],
    ).await.map_err(|e| Some(e.to_string()))?;
    Ok(row.get::<_, bool>(0))
}

pub async fn check_prd_list(
    pool: PgPool,
    start: Option<NaiveDate>,
    end: Option<NaiveDate>,
) -> Result<Option<Vec<CheckListPrD>>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg.query(
        &format!("SELECT {COLS} FROM provision_d WHERE completed=true AND st_date <= $1 AND en_date >= $2 AND {FREE} ORDER BY id"),
        &[&start, &end],
    ).await.map_err(|e| Some(e.to_string()))?;
    Ok(Some(rows.iter().map(map).collect()))
}

pub async fn check_prd_start(
    pool: PgPool,
    start: Option<NaiveDate>,
) -> Result<Option<Vec<CheckListPrD>>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg.query(&format!("SELECT {COLS} FROM provision_d WHERE completed=true AND st_date <= $1 AND en_date >= $1 AND NOT EXISTS (SELECT 1 FROM unnest(COALESCE(s_dates,'{{}}'::date[]), COALESCE(e_dates,'{{}}'::date[])) AS t(s,e) WHERE $1 BETWEEN t.s AND t.e) ORDER BY id"), &[&start])
        .await.map_err(|e| Some(e.to_string()))?;
    Ok(Some(rows.iter().map(map).collect()))
}

pub async fn check_prd_end(
    pool: PgPool,
    end: Option<NaiveDate>,
) -> Result<Option<Vec<CheckListPrD>>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg.query(&format!("SELECT {COLS} FROM provision_d WHERE completed=true AND st_date <= $1 AND en_date >= $1 AND NOT EXISTS (SELECT 1 FROM unnest(COALESCE(s_dates,'{{}}'::date[]), COALESCE(e_dates,'{{}}'::date[])) AS t(s,e) WHERE $1 BETWEEN t.s AND t.e) ORDER BY id"), &[&end])
        .await.map_err(|e| Some(e.to_string()))?;
    Ok(Some(rows.iter().map(map).collect()))
}
