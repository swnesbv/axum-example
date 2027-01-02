//! SQL рейтинга: агрегат, upsert голоса, отзыв, батч для списков.

use std::collections::HashMap;
use tokio_postgres::Row;

use crate::{common::PgPool, rating::models::RatingAgg};

fn row_agg(key: String, i: &Row) -> RatingAgg {
    RatingAgg {
        key,
        avg: i.get("avg"),
        votes: i.get("votes"),
        my: i.get("my"),
    }
}

/// Агрегат одной записи. user_id = None (гость) -> my = NULL.
pub async fn agg(
    pool: PgPool,
    tab: &str,
    key: &str,
    user_id: Option<i32>,
) -> Result<RatingAgg, String> {
    let pg = pool.get().await.map_err(|e| e.to_string())?;
    let i = pg
        .query_one(
            "SELECT COALESCE(ROUND(AVG(value)::numeric, 1), 0)::float8 AS avg,
                    COUNT(*)::bigint AS votes,
                    (SELECT value FROM ratings WHERE tab=$1 AND key=$2 AND user_id=$3) AS my
             FROM ratings WHERE tab=$1 AND key=$2;",
            &[&tab, &key, &user_id],
        )
        .await
        .map_err(|e| e.to_string())?;
    Ok(row_agg(key.to_string(), &i))
}

/// Один голос на (tab, key, user_id): повторный POST меняет оценку.
pub async fn vote(
    pool: PgPool,
    tab: &str,
    key: &str,
    user_id: i32,
    value: i16,
) -> Result<(), String> {
    let pg = pool.get().await.map_err(|e| e.to_string())?;
    pg.execute(
        "INSERT INTO ratings (tab, key, user_id, value, created_at)
         VALUES ($1, $2, $3, $4, NOW())
         ON CONFLICT (tab, key, user_id)
         DO UPDATE SET value = EXCLUDED.value, updated_at = NOW();",
        &[&tab, &key, &user_id, &value],
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn unvote(pool: PgPool, tab: &str, key: &str, user_id: i32) -> Result<(), String> {
    let pg = pool.get().await.map_err(|e| e.to_string())?;
    pg.execute(
        "DELETE FROM ratings WHERE tab=$1 AND key=$2 AND user_id=$3;",
        &[&tab, &key, &user_id],
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Батч-агрегаты для страниц-списков: один запрос на всю страницу.
/// Записи без голосов возвращаются с avg=0, votes=0.
pub async fn batch(
    pool: PgPool,
    tab: &str,
    keys: &[String],
    user_id: Option<i32>,
) -> Result<Vec<RatingAgg>, String> {
    let pg = pool.get().await.map_err(|e| e.to_string())?;
    let rows = pg
        .query(
            "SELECT key,
                    ROUND(AVG(value)::numeric, 1)::float8 AS avg,
                    COUNT(*)::bigint AS votes,
                    MAX(value) FILTER (WHERE user_id = $3) AS my
             FROM ratings
             WHERE tab=$1 AND key = ANY($2)
             GROUP BY key;",
            &[&tab, &keys, &user_id],
        )
        .await
        .map_err(|e| e.to_string())?;

    let mut found: HashMap<String, RatingAgg> = rows
        .iter()
        .map(|r| {
            let k: String = r.get("key");
            (k.clone(), row_agg(k, r))
        })
        .collect();

    Ok(keys
        .iter()
        .map(|k| {
            found.remove(k).unwrap_or_else(|| RatingAgg {
                key: k.clone(),
                ..Default::default()
            })
        })
        .collect())
}
