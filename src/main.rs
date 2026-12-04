use std::net::{Ipv4Addr, SocketAddr};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::Duration
};
use tokio::sync::broadcast;
use tokio::net::TcpListener;
use tokio_postgres::NoTls;
use bb8_postgres::PostgresConnectionManager;
use axum::Router;

use m::auth::models::{AuthRedis};
use m::chats::models::{RoomChat, UserChat};

use m::distribution::routes_assets;

use m::distribution::routes_photo;

use m::distribution::routes_index;
use m::distribution::routes_account;
use m::distribution::routes_booking;
use m::distribution::routes_provision;
use m::distribution::routes_room_chats;
use m::distribution::routes_user_chats;
use m::distribution::routes_products;
use m::distribution::routes_purchases;
use m::distribution::routes_subscriptions;
use m::distribution::routes_comments;
use m::distribution::routes_schedule;

#[tokio::main]
async fn main() {

    // ..
    let cfg = dotenv::var("DATABASE_URL").expect("DB_URL must be set");
    let manager   = PostgresConnectionManager::new_from_stringlike(
        &cfg, NoTls
    ).unwrap();
    let pool   = bb8::Pool::builder()
                  .max_size(20)
                  .connection_timeout(Duration::from_secs(5))
                  .build(manager).await.unwrap();
    // ..
    let client = redis::Client::open("redis://localhost").unwrap();
    let conn   = bb8::Pool::builder().max_size(20).build(client).await.unwrap();
    // ..
    let a = Arc::new(AuthRedis {
        pool: pool.clone(),
        conn: conn.clone(),
    });
    let b = RoomChat {
        rooms: Mutex::new(HashMap::new()),
        pool: pool.clone(),
        conn: conn.clone()
    };
    let chat_rm_router = routes_room_chats::rt(Arc::new(b));
    let user_set = Mutex::new(HashSet::new());
    let (tx, _rx) = broadcast::channel(100);
    let c = UserChat {
        user_set,
        tx,
        pool: pool.clone(),
        conn: conn.clone(),
    };
    let chat_us_state = Arc::new(c);
    let chat_us_router = routes_user_chats::rt(chat_us_state);

    let routers = vec![
        routes_assets::build_rt(),
        routes_photo::rt(a.clone()),
        routes_index::rt(a.clone()),
        routes_booking::rt(a.clone()),
        routes_provision::rt(a.clone()),
        routes_account::rt(a.clone()).await,
        routes_subscriptions::rt(a.clone()),
        routes_products::rt(a.clone()),
        routes_purchases::rt(a.clone()),
        routes_comments::rt(a.clone()),
        routes_schedule::rt(a.clone()),
        chat_rm_router,
        chat_us_router
    ];
    let mut app = Router::new();
    for r in routers { app = app.merge(r); }

    let addr = SocketAddr::from((Ipv4Addr::UNSPECIFIED, 8000));
    let listener = TcpListener::bind(&addr).await.unwrap();
    println!(" listening on.. {:?}", addr);
    axum::serve(listener, app.into_make_service())
        .await
        .unwrap();
}
