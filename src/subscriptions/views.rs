use crate::{auth::models::AuToken, common::PgPool, subscriptions::models::Key};

pub async fn insert_ssc_user(
    pool: PgPool,
    user_id: i32,
    title: &str,
    description: &str,
    to_user: i32,
    user: AuToken,
) -> Result<u64, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let v = serde_json::to_value(Key {
        email: user.email,
        name: user.username,
    })
    .map_err(|e| Some(e.to_string()))?;
    pg.execute("INSERT INTO subscriptions (user_id, title, description, to_user, additionally, created_at) VALUES ($1,$2,$3,$4,$5,now())",
        &[&user_id, &title, &description, &to_user, &v]).await.map_err(|e| Some(e.to_string()))
}

pub async fn insert_ssc_group(
    pool: PgPool,
    user_id: i32,
    title: &str,
    description: &str,
    to_group: i32,
    user: AuToken,
) -> Result<u64, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    // FIX: additionally как JSON (был String → ошибка типа); dialogue не int[] (колонка TEXT) — оставляем NULL
    let v = serde_json::to_value(Key {
        email: user.email,
        name: user.username,
    })
    .map_err(|e| Some(e.to_string()))?;
    pg.execute("INSERT INTO subscriptions (user_id, title, description, to_group, additionally, created_at) VALUES ($1,$2,$3,$4,$5,now())",
        &[&user_id, &title, &description, &to_group, &v]).await.map_err(|e| Some(e.to_string()))
}

pub async fn resolution_user(
    pool: PgPool,
    id: i32,
    dialogue: String,
) -> Result<u64, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    pg.execute(
        "UPDATE subscriptions SET dialogue=$2, completed=$3, updated_at=now() WHERE id=$1",
        &[&id, &dialogue, &true],
    )
    .await
    .map_err(|e| Some(e.to_string()))
}

// FIX: dialogue — TEXT, ARRAY_APPEND неприменим; принимаем строку dialogue как в resolution_user
pub async fn resolution_group(
    pool: PgPool,
    id: i32,
    dialogue: String,
) -> Result<u64, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    pg.execute(
        "UPDATE subscriptions SET dialogue=$2, completed=$3, updated_at=now() WHERE id=$1",
        &[&id, &dialogue, &true],
    )
    .await
    .map_err(|e| Some(e.to_string()))
}
