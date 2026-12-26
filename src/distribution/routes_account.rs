use axum::{Router, routing::get};
use std::sync::Arc;

use crate::{
    auth::handlers, auth::models::AuthRedis, comments, import_export, profile, subscriptions,
};

pub fn templates() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "password_change",
            include_str!("../../tps/profile/password_change.html"),
        ),
        (
            "update_account",
            include_str!("../../tps/profile/update.html"),
        ),
        (
            "users_account",
            include_str!("../../tps/profile/users.html"),
        ),
        ("user_account", include_str!("../../tps/profile/user.html")),
        ("signup", include_str!("../../tps/profile/signup.html")),
        ("login", include_str!("../../tps/login.html")),
    ]
}
pub fn rt(state: Arc<AuthRedis>) -> Router {
    Router::new()
        .nest(
            "/account",
            Router::new()
                .route(
                    "/users",
                    get(profile::handlers::users).post(subscriptions::creat::post_ssc_user),
                )
                .route("/who-is-who", get(profile::handlers::users))
                .route(
                    "/user/{name}",
                    get(profile::handlers::user).post(comments::creat::post_creat_cmt_user),
                )
                .route(
                    "/signup",
                    get(profile::accreditation::get_signup)
                        .post(profile::accreditation::post_signup),
                )
                .route(
                    "/login",
                    get(handlers::get_login).post(handlers::post_login),
                )
                .route("/logout", get(profile::accreditation::logout))
                .route(
                    "/update",
                    get(profile::accreditation::get_update_user)
                        .post(profile::accreditation::post_update_user),
                )
                .route(
                    "/password-change",
                    get(profile::accreditation::get_password_change)
                        .post(profile::accreditation::post_password_change),
                )
                .route(
                    "/delete-user/{user_id}",
                    axum::routing::post(profile::accreditation::del_user_handler),
                )
                .route(
                    "/export-users",
                    get(import_export::handlers::export_users_csv),
                )
                .route(
                    "/import-users",
                    get(import_export::handlers::import_users_form)
                        .post(import_export::handlers::import_users_csv),
                ),
        )
        .with_state(state)
}
