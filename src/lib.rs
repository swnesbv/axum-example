pub mod ctx;
pub mod common;
pub mod pgnation;

pub mod distribution {
    pub mod partials;
    pub mod routes_account;
    pub mod routes_assets;
    pub mod routes_booking;
    pub mod routes_comments;
    pub mod routes_index;
    pub mod routes_photo;
    pub mod routes_products;
    pub mod routes_provision;
    pub mod routes_purchases;
    pub mod routes_room_chats;
    pub mod routes_schedule;
    pub mod routes_subscriptions;
    pub mod routes_user_chats;
}
pub mod util {
    pub mod r_body;
    pub mod dt;
}
pub mod auth {
    pub mod check;
    pub mod handlers;
    pub mod models;
    pub mod repository;
    pub mod views;
}
pub mod profile {
    pub mod accreditation;
    pub mod handlers;
    pub mod models;
    pub mod views;
}
pub mod subscriptions {
    pub mod creat;
    pub mod handlers;
    pub mod models;
    pub mod repository;
    pub mod views;
}
pub mod chats {
    pub mod handler_rm;
    pub mod handler_us;
    pub mod handlers;
    pub mod models;
    pub mod repository;
    pub mod views;
}
pub mod provision {
    pub mod creat;
    pub mod dates;
    pub mod handlers;
    pub mod hours;
    pub mod models;
    pub mod repository;
}
pub mod booking {
    pub mod creat;
    pub mod dates;
    pub mod handlers;
    pub mod hours;
    pub mod models;
    pub mod repository;
}
pub mod photo {
    pub mod creat;
    pub mod handlers;
    pub mod models;
    pub mod repository;
    pub mod views;
}
pub mod import_export {
    pub mod handlers;
    pub mod models;
    pub mod repository;
    pub mod views;
}
pub mod comments {
    pub mod cmtjson;
    pub mod creat;
    pub mod creat_cmtjson;
    pub mod creat_dict;
    pub mod dict;
    pub mod handlers;
    pub mod handlers_id;
    pub mod models;
    pub mod pages_jsonb;
    pub mod repository;
    pub mod repository_id;
    pub mod store;
    pub mod views;
    pub mod views_id;
}
pub mod products {
    pub mod creat;
    pub mod handlers;
    pub mod models;
    pub mod repository;
    pub mod views;
}
pub mod purchases {
    pub mod handlers;
    pub mod models;
    pub mod order;
    // pub mod repository;
    pub mod views;
}
pub mod schedule {
    pub mod creat;
    pub mod handlers;
    pub mod models;
    pub mod views;
}