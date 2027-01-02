use axum::{Extension, Router};
use bb8_postgres::PostgresConnectionManager;
use bb8_redis::RedisConnectionManager;
use dashmap::{DashMap, DashSet};
use std::net::{Ipv4Addr, SocketAddr};
use std::{sync::Arc, time::Duration};
use tera::Tera;
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tokio_postgres::NoTls;

use m::auth::models::AuthRedis;
use m::chats::models::{RoomChat, UserChat};

use m::distribution::partials;
use m::distribution::routes_assets;

use m::distribution::routes_photo;

use m::distribution::routes_account;
use m::distribution::routes_booking;
use m::distribution::routes_comments;
use m::distribution::routes_index;
use m::distribution::routes_products;
use m::distribution::routes_provision;
use m::distribution::routes_purchases;
use m::distribution::routes_rating;
use m::distribution::routes_room_chats;
use m::distribution::routes_schedule;
use m::distribution::routes_subscriptions;
use m::distribution::routes_user_chats;

#[tokio::main]
async fn main() {
    // ..
    dotenvy::dotenv().ok();
    let cfg = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pg_config: tokio_postgres::Config = cfg
        .parse()
        .expect("DATABASE_URL is not a valid postgres URL");
    let pg = PostgresConnectionManager::new(pg_config, NoTls);
    let pool = bb8::Pool::builder()
        .max_size(20)
        .connection_timeout(Duration::from_secs(5))
        .build(pg)
        .await
        .expect("postgres pool");
    // ..
    let redis_url =
        std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".to_owned());
    let manager = RedisConnectionManager::new(redis_url).expect("REDIS_URL is invalid");
    let conn = bb8::Pool::builder()
        .max_size(20)
        .connection_timeout(Duration::from_secs(5))
        .build(manager)
        .await
        .expect("redis pool");
    // ..
    pool.get().await.expect("postgres unreachable");
    conn.get().await.expect("redis unreachable");
    // ..
    let (tx, _) = broadcast::channel::<String>(100);
    let a = Arc::new(AuthRedis {
        pool: pool.clone(),
        conn: conn.clone(),
    });
    let b = Arc::new(RoomChat {
        rooms: DashMap::new(),
        pool: pool.clone(),
        conn: conn.clone(),
    });
    let c = Arc::new(UserChat {
        user_set: DashSet::new(),
        tx,
        pool: pool.clone(),
        conn: conn.clone(),
    });

    let mut templates = Vec::new();
    for pack in [
        partials::partials(),
        routes_account::templates(),
        routes_booking::templates(),
        routes_products::templates(),
        routes_purchases::templates(),
        routes_comments::templates(),
        routes_schedule::templates(),
        routes_subscriptions::templates(),
        routes_provision::templates(),
        routes_index::templates(),
        routes_photo::templates(),
        routes_room_chats::templates(),
        routes_user_chats::templates(),
        routes_rating::templates(),
    ] {
        templates.extend(pack);
    }
    let mut tera = Tera::default();
    tera.add_raw_templates(templates).expect("templates");
    tera.autoescape_on(vec![""]);

    let mut app = Router::new();
    for r in [
        routes_assets::build_rt(),
        routes_photo::rt(a.clone()),
        routes_index::rt(a.clone()),
        routes_booking::rt(a.clone()),
        routes_provision::rt(a.clone()),
        routes_account::rt(a.clone()),
        routes_subscriptions::rt(a.clone()),
        routes_products::rt(a.clone()),
        routes_purchases::rt(a.clone()),
        routes_comments::rt(a.clone()),
        routes_schedule::rt(a.clone()),
        routes_room_chats::rt(b.clone()),
        routes_user_chats::rt(c.clone()),
        routes_rating::rt(a.clone()),
    ] {
        app = app.merge(r);
    }
    app = app.layer(Extension(Arc::new(tera)));

    let addr = SocketAddr::from((Ipv4Addr::UNSPECIFIED, 8000));
    let listener = TcpListener::bind(addr).await.expect("bind :8000");
    println!(" listening on.. {:?}", addr);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .expect("server error");
}
