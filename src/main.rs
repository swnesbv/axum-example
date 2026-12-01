use std::net::{Ipv4Addr, SocketAddr};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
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
    let pool     = bb8::Pool::builder().build(manager).await.unwrap();
    // ..
    let client   = redis::Client::open("redis://localhost").unwrap();
    let conn     = bb8::Pool::builder().build(client).await.unwrap();
    // ..

    let a = AuthRedis {
        pool: pool.clone(),
        conn: conn.clone()
    };
    let assets_router = routes_assets::build_rt();

    let photo_router = routes_photo::rt(Arc::new(a.clone()));
    let index_router = routes_index::rt(Arc::new(a.clone()));
    let booking_router = routes_booking::rt(Arc::new(a.clone()));
    let provision_router = routes_provision::rt(Arc::new(a.clone()));
    let account_router = routes_account::rt(Arc::new(a.clone())).await;
    let subscription_router = routes_subscriptions::rt(Arc::new(a.clone()));
    let product_router = routes_products::rt(Arc::new(a.clone()));
    let purchases_router = routes_purchases::rt(Arc::new(a.clone()));
    let comments_router = routes_comments::rt(Arc::new(a.clone()));
    let schedule_router = routes_schedule::rt(Arc::new(a.clone()));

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

    let app = Router::new()
        .merge(assets_router)
        .merge(index_router)
        .without_v07_checks()
        .merge(account_router)
        .merge(subscription_router)
        .without_v07_checks()
        .merge(chat_rm_router)
        .merge(chat_us_router)
        .without_v07_checks()
        .merge(provision_router)
        .merge(booking_router)
        .without_v07_checks()
        .merge(product_router)
        .without_v07_checks()
        .merge(purchases_router)
        .merge(photo_router)
        .without_v07_checks()
        .merge(comments_router)
        .merge(schedule_router);

    let addr = SocketAddr::from((Ipv4Addr::UNSPECIFIED, 8000));
    let listener = TcpListener::bind(&addr).await.unwrap();
    println!(" listening on.. {:?}", addr);
    axum::serve(listener, app.into_make_service())
        .await
        .unwrap();
}
