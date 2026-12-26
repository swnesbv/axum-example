use std::sync::Arc;

use argon2::{Argon2, password_hash::PasswordHasher};
use axum::{
    Extension,
    extract::{Multipart, State},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use tera::Context;

use crate::{
    auth::models::{AllUser, AuthRedis},
    common::Templates,
    import_export::models::ExCsvUser,
    import_export::views::all,
};

// NOTE: для загрузки больших CSV на роут import_users_csv добавьте
//   .layer(axum::extract::DefaultBodyLimit::max(10 * 1024 * 1024))
// (по умолчанию в axum лимит 2 МБ).

const TEMPLATE: &str = "export_csv";

type HtmlErr = (StatusCode, Html<String>);

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

fn render(templates: &Templates, ctx: &Context) -> Html<String> {
    match templates.render(TEMPLATE, ctx) {
        Ok(s) => Html(s),
        Err(e) => Html(format!("Template error: {e}")),
    }
}

fn err_page(templates: &Templates, status: StatusCode, msg: &str) -> HtmlErr {
    let mut ctx = Context::new();
    ctx.insert("err", msg);
    (status, render(templates, &ctx))
}

/// Проверка токена и роли admin. Единая точка вместо трёх копий match.
async fn require_admin(
    i: &AuthRedis,
    headers: HeaderMap,
    templates: &Templates,
) -> Result<(), HtmlErr> {
    match i.ctx(headers).await {
        Ok(Some(t)) => {
            if t.status.iter().any(|s| s.as_str() == "admin") {
                Ok(())
            } else {
                Err(err_page(
                    templates,
                    StatusCode::FORBIDDEN,
                    "Access denied: admin only",
                ))
            }
        }
        Err(Some(err)) => Err(err_page(templates, StatusCode::UNAUTHORIZED, &err)),
        Ok(None) | Err(None) => Err(err_page(
            templates,
            StatusCode::UNAUTHORIZED,
            "Invalid or missing token",
        )),
    }
}

/// Защита от CSV-инъекции (формулы в Excel/LibreOffice).
fn csv_safe(s: &str) -> String {
    match s.chars().next() {
        Some('=') | Some('+') | Some('-') | Some('@') | Some('\t') | Some('\r') => {
            format!("'{s}")
        }
        _ => s.to_string(),
    }
}

fn parse_status(s: &str) -> Vec<String> {
    let v: Vec<String> = s
        .split(',')
        .map(|x| x.trim().to_owned())
        .filter(|x| !x.is_empty())
        .collect();
    if v.is_empty() {
        vec!["user".to_owned()]
    } else {
        v
    }
}

fn build_csv(users: &[AllUser]) -> Result<Vec<u8>, String> {
    let mut wtr = csv::WriterBuilder::new()
        .has_headers(false)
        .from_writer(vec![]);

    wtr.write_record([
        "id",
        "email",
        "username",
        "img",
        "status",
        "created_at",
        "updated_at",
    ])
    .map_err(|e| e.to_string())?;

    for u in users {
        wtr.write_record([
            u.id.to_string(),
            csv_safe(&u.email),
            csv_safe(&u.username),
            csv_safe(u.img.as_deref().unwrap_or("")),
            csv_safe(&u.status.join(",")),
            u.created_at.to_rfc3339(),
            u.updated_at.map(|d| d.to_rfc3339()).unwrap_or_default(),
        ])
        .map_err(|e| e.to_string())?;
    }
    wtr.into_inner().map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// GET: скачать CSV (бывший import_users)
// ---------------------------------------------------------------------------

pub async fn export_users_csv(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    if let Err(e) = require_admin(&i, headers, &templates).await {
        return e.into_response();
    }

    let users = match all(i.pool.clone()).await {
        Ok(u) => u,
        Err(e) => {
            let msg = e.unwrap_or_else(|| "Database error".to_owned());
            return err_page(&templates, StatusCode::INTERNAL_SERVER_ERROR, &msg).into_response();
        }
    };

    match build_csv(&users) {
        Ok(bytes) => (
            [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                (
                    header::CONTENT_DISPOSITION,
                    "attachment; filename=\"users.csv\"",
                ),
            ],
            bytes,
        )
            .into_response(),
        Err(e) => err_page(
            &templates,
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("CSV: {e}"),
        )
        .into_response(),
    }
}

// ---------------------------------------------------------------------------
// GET: страница с формой загрузки (бывший get_export_users)
// ---------------------------------------------------------------------------

pub async fn import_users_form(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    if let Err(e) = require_admin(&i, headers, &templates).await {
        return e.into_response();
    }
    render(&templates, &Context::new()).into_response()
}

// ---------------------------------------------------------------------------
// POST: загрузка CSV (бывший post_export_users)
// Ожидаемые колонки (с заголовком): email,username,password,img,status
// password — открытый пароль, status — роли через запятую.
// ---------------------------------------------------------------------------

pub async fn import_users_csv(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    mut multipart: Multipart,
) -> Response {
    if let Err(e) = require_admin(&i, headers, &templates).await {
        return e.into_response();
    }

    let bad = |msg: String| err_page(&templates, StatusCode::BAD_REQUEST, &msg).into_response();

    // 1. Чтение и разбор CSV (без паник)
    let mut users: Vec<ExCsvUser> = Vec::new();
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(e) => return bad(format!("Multipart: {e}")),
        };
        let data = match field.bytes().await {
            Ok(b) => b,
            Err(e) => return bad(format!("Upload: {e}")),
        };

        let mut rdr = csv::ReaderBuilder::new()
            .has_headers(true)
            .trim(csv::Trim::All)
            .from_reader(data.as_ref());

        for (n, rec) in rdr.deserialize::<ExCsvUser>().enumerate() {
            let line = n + 2; // +1 заголовок, +1 нумерация с единицы
            match rec {
                Ok(r) => {
                    if r.email.is_empty() || r.username.is_empty() || r.password.is_empty() {
                        return bad(format!(
                            "CSV, строка {line}: email, username и password обязательны"
                        ));
                    }
                    users.push(r);
                }
                Err(e) => return bad(format!("CSV, строка {line}: {e}")),
            }
        }
    }

    if users.is_empty() {
        return bad("CSV пуст или файл не передан".to_owned());
    }

    // 2. Хеширование (тяжёлая CPU-операция) — вне async-потока
    let hashed =
        tokio::task::spawn_blocking(move || -> Result<Vec<(ExCsvUser, String)>, String> {
            let argon = Argon2::default();
            let mut out = Vec::with_capacity(users.len());
            for u in users {
                let h = argon
                    .hash_password(u.password.as_bytes())
                    .map_err(|e| format!("Не удалось хешировать пароль для {}: {e}", u.email))?
                    .to_string();
                out.push((u, h));
            }
            Ok(out)
        })
        .await;

    let rows = match hashed {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => {
            return err_page(&templates, StatusCode::INTERNAL_SERVER_ERROR, &e).into_response();
        }
        Err(e) => {
            return err_page(
                &templates,
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("Hash task: {e}"),
            )
            .into_response();
        }
    };

    // 3. Одна транзакция: либо все пользователи, либо никто
    let mut pg = match i.pool.get().await {
        Ok(c) => c,
        Err(e) => {
            return err_page(
                &templates,
                StatusCode::INTERNAL_SERVER_ERROR,
                &e.to_string(),
            )
            .into_response();
        }
    };
    let tx = match pg.transaction().await {
        Ok(t) => t,
        Err(e) => {
            return err_page(
                &templates,
                StatusCode::INTERNAL_SERVER_ERROR,
                &e.to_string(),
            )
            .into_response();
        }
    };

    for (n, (u, hash)) in rows.iter().enumerate() {
        let status = parse_status(&u.status);
        let res = tx
            .execute(
                "INSERT INTO users(email, username, password, img, status, created_at) \
                 VALUES ($1,$2,$3,$4,$5,now())",
                &[&u.email, &u.username, hash, &u.img, &status],
            )
            .await;

        if let Err(e) = res {
            // tx дропается без commit => автоматический rollback
            return err_page(
                &templates,
                StatusCode::BAD_REQUEST,
                &format!(
                    "Строка {}: {e}. Импорт отменён, ничего не сохранено.",
                    n + 2
                ),
            )
            .into_response();
        }
    }

    if let Err(e) = tx.commit().await {
        return err_page(
            &templates,
            StatusCode::INTERNAL_SERVER_ERROR,
            &e.to_string(),
        )
        .into_response();
    }

    let mut ctx = Context::new();
    ctx.insert("csv_details", &format!("Ok! Imported {} users", rows.len()));
    render(&templates, &ctx).into_response()
}
