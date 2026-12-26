use axum::{
    extract::{FromRef, FromRequestParts},
    http::request::Parts,
    http::{HeaderMap, StatusCode},
};
use bb8_postgres::PostgresConnectionManager;
use std::sync::Arc;
use tera::Tera;
use tokio_postgres::NoTls;

pub type Templates = Arc<Tera>;

pub type PgPool = bb8::Pool<PostgresConnectionManager<NoTls>>;
pub type RedisPool = bb8::Pool<bb8_redis::RedisConnectionManager>;

pub struct RedisConn(pub bb8::PooledConnection<'static, bb8_redis::RedisConnectionManager>);
impl<S> FromRequestParts<S> for RedisConn
where
    RedisPool: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = (StatusCode, String);

    async fn from_request_parts(_parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let rd = RedisPool::from_ref(state);
        let conn = rd
            .get_owned()
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        Ok(Self(conn))
    }
}

#[derive(Clone, Debug)]
pub struct DoubleConn {
    pub pool: PgPool,
    pub conn: RedisPool,
}

use serde_json::map::Iter as MapIter;
use serde_json::{Value, json};
use std::iter::Enumerate;
use std::slice::Iter;
use std::str::Chars;

pub enum KvIter<'a> {
    StrIter(Enumerate<Chars<'a>>),
    ArrIter(Enumerate<Iter<'a, Value>>),
    MapIter(MapIter<'a>),
}
impl<'a> Iterator for KvIter<'a> {
    type Item = (Value, Value);
    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::StrIter(chars) => {
                let (idx, character) = chars.next()?;
                Some((json!(idx), json!(character)))
            }
            Self::ArrIter(values) => {
                let (idx, value) = values.next()?;
                Some((json!(idx), value.clone()))
            }
            Self::MapIter(items) => {
                let (key, value) = items.next()?;
                Some((json!(key), value.clone()))
            }
        }
    }
}
pub trait IntoKvIter {
    fn items(&self) -> Option<KvIter<'_>>;
}
impl IntoKvIter for Value {
    fn items(&self) -> Option<KvIter<'_>> {
        Some(match self {
            Value::String(string) => KvIter::StrIter(string.chars().enumerate()),
            Value::Array(values) => KvIter::ArrIter(values.iter().enumerate()),
            Value::Object(map) => KvIter::MapIter(map.iter()),
            _ => return None,
        })
    }
}

pub fn to_token(headers: HeaderMap, name: String) -> Result<Option<String>, Option<String>> {
    let Some(h) = headers.get("Cookie") else {
        return Err(None);
    };
    let s = h.to_str().map_err(|e| Some(e.to_string()))?;
    Ok(s.split(';')
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_string()))
}

pub fn parse_dt(s: &str) -> Option<chrono::NaiveDateTime> {
    let s = s.trim();
    for f in [
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%d %H:%M:%S",
    ] {
        if let Ok(d) = chrono::NaiveDateTime::parse_from_str(s, f) {
            return Some(d);
        }
    }
    None
}

pub fn to_bool(c: &str) -> Option<bool> {
    match c.trim().to_lowercase().as_str() {
        "true" | "t" | "yes" | "y" | "on" | "1" => Some(true),
        "false" | "f" | "no" | "n" | "off" | "0" => Some(false),
        _ => None,
    }
}
pub fn to_vec_bool(v: Vec<&str>) -> Option<Vec<bool>> {
    v.iter().map(|i| to_bool(i)).collect()
}

/*fn main() {
    let a = vec!["1", "0", "1", "n"];
    let c = to_vec_bool(a);
    println!("c = {:?}", c);

    let mut f = Vec::new();
    if let Some(v) = c {
        for i in v {
            if i {
                f.push(i);
            }
        }
    }
    println!("f.. {:?}", f);
}*/

/*fn main() {
    let a = vec!["1", "0", "1", "0"];
    let b = vec![1, 2, 3, 4];
    let c = to_bool(a);
    println!("c = {:?}", c);

    let mut f: Vec<i32> = vec![];
    for (d,e) in c.iter().zip(b.iter()) {
        if *d == true {
            f.push(*e);
        }
    }
    println!("f.. {:?}", f);
}*/
