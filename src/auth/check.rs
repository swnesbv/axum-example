use axum::{http::header::{HeaderMap}};
use redis::AsyncCommands;

use crate::{
    common::{RedisPool},
    auth::models::{AuToken, KeyEmail},
    auth::views::{a_read, b_claims},
};

pub async fn in_check(
    conn: RedisPool, headers: HeaderMap,
) -> Result<Option<AuToken>, Option<String>> {

    let mut visit = String::from("");
    let mut token = AuToken::default();
    let mut session = String::from("");

    let a = match headers.get("Cookie") {
        Some(expr) => expr,
        None => return Err(None),
    };
    let s: String = match a.to_str() {
        Ok(expr) => expr.to_string(),
        Err(err) => return Err(Some(err.to_string())),
    };
    let ss = s.replace("; ", ";");
    let all: Vec<&str> = ss.split(";").collect();
    all.iter().for_each(|i: &&str| {
            if i.split("=").next() == Some("sess") {
                session.push_str(i.split("=").last().unwrap());
            }
        }
    );
    // ..Redis
    let mut rs = match conn.get().await {
        Ok(expr) => expr,
        Err(err) => return Err(Some(err.to_string()))
    };
    let sess: String = rs.get(session).await.unwrap_or("No..".to_string());

    let j: KeyEmail = match serde_json::from_str(&sess) {
        Ok(expr) => expr,
        Err(err) => return Err(Some(err.to_string()))
    };

    let key:   String = j.key;
    let email: String = j.email;
    let sstr = dotenv::var("Sstr").expect("Sstr must be set");
    let path = sstr.to_string() + &email + "/" + &key + ".der";
    //..
    for i in all.iter() {
        if i.split("=").next() == Some("visit") {
            visit.push_str(i.split("=").last().unwrap());
            let key = match a_read(path.clone()).await {
                Ok(expr) => expr,
                Err(Some(err)) => return Err(Some(err.to_string())),
                Err(None) => return Err(None)
            };
            let claims = match b_claims(&key, visit.clone()).await {
                Ok(expr) => expr,
                Err(Some(err)) => return Err(Some(err.to_string())),
                Err(None) => return Err(None)
            };
            token = claims.custom;
        }
    }
    Ok(Some(token))
}