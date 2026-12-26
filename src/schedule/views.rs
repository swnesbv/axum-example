use crate::{
    common::PgPool,
    schedule::models::{Places, Recording, Schedule},
};
use chrono::{NaiveDateTime, Utc};

fn map_sch(i: &tokio_postgres::Row) -> Schedule {
    Schedule {
        id: i.get("id"),
        user_id: i.get("user_id"),
        title: i.get("title"),
        description: i.get("description"),
        st_hour: i.get("st_hour"),
        en_hour: i.get("en_hour"),
        hours: i.get("hours"),
        occupied: i.get("occupied"),
        places: i.get("places"),
        non_places: i.get("non_places"),
        completed: i.get("completed"),
        created_at: i.get("created_at"),
        updated_at: i.get("updated_at"),
    }
}

pub async fn all_sch(pool: PgPool) -> Result<Vec<Schedule>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg
        .query("SELECT * FROM schedule;", &[])
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(rows.iter().map(map_sch).collect())
}
pub async fn details(pool: PgPool, to_schedule: i32) -> Result<String, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let i = pg
        .query_one("SELECT title FROM schedule WHERE id=$1", &[&to_schedule])
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(i.get::<_, String>("title"))
}
pub async fn all_rec(pool: PgPool) -> Result<Vec<Recording>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg
        .query("SELECT * FROM recording", &[])
        .await
        .map_err(|e| Some(e.to_string()))?;
    // FIX: колонки places/tickets (были en_hour/hours — их нет в recording)
    Ok(rows
        .iter()
        .map(|i| Recording {
            id: i.get("id"),
            user_id: i.get("user_id"),
            to_schedule: i.get("to_schedule"),
            record_d: i.get("record_d"),
            record_h: i.get("record_h"),
            places: i.get("places"),
            tickets: i.get("tickets"),
            completed: i.get("completed"),
            created_at: i.get("created_at"),
            updated_at: i.get("updated_at"),
        })
        .collect())
}
pub fn selection(a: Vec<NaiveDateTime>, b: Vec<NaiveDateTime>) -> Vec<NaiveDateTime> {
    a.into_iter().filter(|i| !b.contains(i)).collect()
}
pub fn int_selection(a: Vec<i32>, b: Vec<i32>) -> Vec<i32> {
    a.into_iter().filter(|i| !b.contains(i)).collect()
}

pub async fn sch_select(pool: PgPool) -> Result<Vec<Schedule>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg
        .query(
            "SELECT * FROM schedule WHERE en_hour >= $1",
            &[&Utc::now().naive_utc()],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    let mut r: Vec<Schedule> = rows.iter().map(map_sch).collect();
    for i in &mut r {
        if let Some(item) = &i.occupied {
            // FIX: без unwrap и без раннего return (фильтруются все записи)
            let free = selection(i.hours.clone().unwrap_or_default(), item.clone());
            i.hours = Some(free);
        }
    }
    Ok(r)
}
pub async fn places_select(pool: PgPool) -> Result<Vec<Places>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg.query(
        "SELECT id, user_id, title, description, hours, places, non_places, completed, created_at, updated_at FROM schedule WHERE CURRENT_TIMESTAMP <= ANY (hours)", &[],
    ).await.map_err(|e| Some(e.to_string()))?;
    let mut r: Vec<Places> = rows
        .iter()
        .map(|i| Places {
            id: i.get("id"),
            user_id: i.get("user_id"),
            title: i.get("title"),
            description: i.get("description"),
            hours: i.get("hours"),
            places: i.get("places"),
            non_places: i.get("non_places"),
            completed: i.get("completed"),
            created_at: i.get("created_at"),
            updated_at: i.get("updated_at"),
        })
        .collect();
    for i in &mut r {
        if let Some(item) = &i.non_places {
            let free = int_selection(i.places.clone().unwrap_or_default(), item.clone()); // FIX
            i.places = Some(free);
        }
    }
    Ok(r)
}

pub async fn details_sch(pool: PgPool, id: i32) -> Result<Schedule, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let i = pg
        .query_one("SELECT * FROM schedule WHERE id=$1", &[&id])
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(map_sch(&i))
}
