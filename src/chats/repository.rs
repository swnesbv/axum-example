use crate::{
    chats::models::{DialogueChat, Public, Room},
    common::PgPool,
    subscriptions::models::ToDialogue,
};

// FIX: Result вместо паники; query_scalar + first()
pub async fn total_public(pool: PgPool, user_id: i32) -> Result<i64, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let r: Vec<i64> = pg
        .query_scalar(
            "SELECT COUNT(*) FROM chat_public WHERE user_id=$1;",
            &[&user_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(r.first().copied().unwrap_or(0))
}
pub async fn total_dialogue(pool: PgPool, user_id: i32) -> Result<i64, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let r: Vec<i64> = pg
        .query_scalar(
            "SELECT COUNT(*) FROM chat_room WHERE user_id=$1;",
            &[&user_id],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(r.first().copied().unwrap_or(0))
}

pub async fn user_id_public(
    pool: PgPool,
    user_id: i32,
    limit: i64,
    offset: i64,
) -> Result<Vec<Public>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg
        .query(
            "SELECT * FROM chat_public WHERE user_id=$1 ORDER BY id LIMIT $2 OFFSET $3",
            &[&user_id, &limit, &offset],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(rows
        .iter()
        .map(|i| Public {
            id: i.get(0),
            user_id: i.get(1),
            joined: i.get(2),
            came_out: i.get(3),
            message: i.get(4),
            created_at: i.get(5),
        })
        .collect())
}
pub async fn user_id_dialogue(
    pool: PgPool,
    user_id: i32,
    limit: i64,
    offset: i64,
) -> Result<Vec<Room>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg
        .query(
            "SELECT * FROM chat_room WHERE user_id=$1 ORDER BY id LIMIT $2 OFFSET $3",
            &[&user_id, &limit, &offset],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(rows
        .iter()
        .map(|i| Room {
            id: i.get(0),
            user_id: i.get(1),
            joined: i.get(2),
            came_out: i.get(3),
            message: i.get(4),
            room: i.get(5),
            created_at: i.get(6),
        })
        .collect())
}

// FIX bb8: один запрос вместо соединения на каждый id (N+1)
pub async fn vec_del_public(pool: PgPool, id: Vec<i32>, user_id: i32) -> Result<(), String> {
    let pg = pool.get().await.map_err(|e| e.to_string())?;
    pg.execute(
        "DELETE FROM chat_public WHERE id = ANY($1) AND user_id=$2",
        &[&id, &user_id],
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}
pub async fn vec_del_dialogue(pool: PgPool, id: Vec<i32>, user_id: i32) -> Result<(), String> {
    let pg = pool.get().await.map_err(|e| e.to_string())?;
    pg.execute(
        "DELETE FROM chat_room WHERE id = ANY($1) AND user_id=$2",
        &[&id, &user_id],
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn all_public(pool: PgPool) -> Result<Vec<Public>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg
        .query("SELECT * FROM chat_public;", &[])
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(rows
        .iter()
        .map(|i| Public {
            id: i.get(0),
            user_id: i.get(1),
            joined: i.get(2),
            came_out: i.get(3),
            message: i.get(4),
            created_at: i.get(5),
        })
        .collect())
}

pub async fn ssc_dialogue(pool: PgPool, to_user: i32) -> Result<Vec<ToDialogue>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg.query(
        "SELECT to_user, additionally, completed FROM subscriptions WHERE to_user=$1 AND completed=$2;",
        &[&to_user, &true],
    ).await.map_err(|e| Some(e.to_string()))?;
    Ok(rows
        .iter()
        .map(|i| ToDialogue {
            to_user: i.get(0),
            additionally: i.get(1),
            completed: i.get(2),
        })
        .collect())
}

pub async fn to_room(pool: PgPool, room: String) -> Result<Vec<Room>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg.query(
        "SELECT id,user_id,joined,came_out,message,room,created_at FROM chat_room WHERE room=$1;",
        &[&room],
    ).await.map_err(|e| Some(e.to_string()))?;
    Ok(rows
        .iter()
        .map(|i| Room {
            id: i.get(0),
            user_id: i.get(1),
            joined: i.get(2),
            came_out: i.get(3),
            message: i.get(4),
            room: i.get(5),
            created_at: i.get(6),
        })
        .collect())
}

pub async fn to_dialogue(pool: PgPool, dialogue: String) -> Result<DialogueChat, String> {
    let pg = pool.get().await.map_err(|e| e.to_string())?;
    let result = pg
        .query(
            "SELECT user_id, to_user FROM subscriptions WHERE dialogue=$1",
            &[&dialogue],
        )
        .await
        .map_err(|e| e.to_string())?;
    let Some(i) = result.first() else {
        return Err("dialogue not found".into());
    };
    Ok(DialogueChat {
        user_id: i.get(0),
        to_user: i.get(1),
    })
}

// FIX: без unwrap на pool.get
pub async fn del_public(pool: PgPool, id: i32, user_id: i32) -> bool {
    let Ok(pg) = pool.get().await else {
        return false;
    };
    pg.execute(
        "DELETE FROM chat_public WHERE id=$1 AND user_id=$2",
        &[&id, &user_id],
    )
    .await
    .is_ok()
}
pub async fn del_dialogue(pool: PgPool, id: i32, user_id: i32) -> bool {
    let Ok(pg) = pool.get().await else {
        return false;
    };
    pg.execute(
        "DELETE FROM chat_room WHERE id=$1 AND user_id=$2",
        &[&id, &user_id],
    )
    .await
    .is_ok()
}
