use std::{
    fs,
    fs::File,
    io::{self, Cursor, Read},
    path::Path,
    sync::Arc,
};

use axum::{
    Extension,
    extract::{Multipart, State},
    http::{StatusCode, header::HeaderMap},
    response::{Html, IntoResponse, Redirect, Response},
};
use chrono::Utc;
use tera::Context;
use zip::ZipArchive;

use crate::{
    auth::models::AuthRedis,
    common::Templates,
    photo::models::FormSlider,
    photo::repository::{add_msg, zip_collection},
    photo::views::insert_collection,
    products::views::user_products,
};

// ───────────────────────── лимиты ─────────────────────────

const MAX_ZIP_BYTES: usize = 20 * 1024 * 1024; // весь архив
const MAX_IMG_BYTES: u64 = 10 * 1024 * 1024; // один файл внутри архива
const MAX_AVATAR_BYTES: usize = 5 * 1024 * 1024; // фото профиля
const MAX_ZIP_ENTRIES: usize = 1000; // записей в архиве
const MAX_SLIDES: usize = 10; // картинок в коллекции / слайдере
const MAX_TITLE_CHARS: usize = 200;
const MAX_DESC_CHARS: usize = 2000;

const MSG_NO_AUTH: &str = "Caramba bullfighting and damn it";

// ───────────────────────── помощники ─────────────────────────

/// Рендер шаблона с нужным статусом. Ошибка шаблона не роняет процесс.
fn render(t: &Templates, name: &str, ctx: &Context, status: StatusCode) -> Response {
    match t.render(name, ctx) {
        Ok(body) => (status, Html(body)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("template error: {e}"),
        )
            .into_response(),
    }
}

fn fail(t: &Templates, tpl: &str, status: StatusCode, msg: &str) -> Response {
    let mut ctx = Context::new();
    ctx.insert("err", msg);
    render(t, tpl, &ctx, status)
}

fn no_auth(t: &Templates, tpl: &str) -> Response {
    let mut ctx = Context::new();
    ctx.insert("is_no", MSG_NO_AUTH);
    render(t, tpl, &ctx, StatusCode::UNAUTHORIZED)
}

/// Разрешённые расширения картинок. Всё остальное (html, svg, php…) отбрасывается.
fn safe_ext(name: &str) -> Option<&'static str> {
    match Path::new(name)
        .extension()?
        .to_str()?
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => Some("jpg"),
        "png" => Some("png"),
        "webp" => Some("webp"),
        "gif" => Some("gif"),
        _ => None,
    }
}

/// Процентное кодирование для компонента URL (имя пользователя может быть не ASCII).
fn pct(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                o.push(b as char)
            }
            _ => o.push_str(&format!("%{:02X}", b)),
        }
    }
    o
}

fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Путь картинки от клиента должен лежать в каталоге самого пользователя.
fn img_path_ok(p: &str, prefixes: &[String]) -> bool {
    !p.contains("..") && !p.contains('\\') && prefixes.iter().any(|x| p.starts_with(x.as_str()))
}

/// Принадлежит ли продукт пользователю.
/// Предполагается таблица `products` с колонками `id` и `user_id`.
async fn owns_product(i: &AuthRedis, user_id: i32, product_id: i32) -> Result<bool, String> {
    let pg = i.pool.get().await.map_err(|e| e.to_string())?;
    let row = pg
        .query_opt(
            "SELECT 1 FROM products WHERE id=$1 AND user_id=$2",
            &[&product_id, &user_id],
        )
        .await
        .map_err(|e| e.to_string())?;
    Ok(row.is_some())
}

/// Распаковка архива. Блокирующая, вызывать только из `spawn_blocking`.
/// Архив читается из памяти, временных файлов нет, имена файлов из архива
/// в путь не попадают (только счётчик и проверенное расширение).
fn extract_zip(data: Vec<u8>, user_id: i32) -> Result<Vec<String>, String> {
    let mut archive =
        ZipArchive::new(Cursor::new(data)).map_err(|e| format!("некорректный zip: {e}"))?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err("слишком много файлов в архиве".to_string());
    }

    // Метка времени считается один раз: все файлы архива лежат в одном каталоге.
    let stamp = Utc::now().format("%d%m%Y%H%M%S%3f").to_string();
    let dir = format!("./static/assets/photo/slider/{}/{}", user_id, stamp);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let mut urls: Vec<String> = Vec::new();

    for idx in 0..archive.len() {
        if urls.len() >= MAX_SLIDES {
            break;
        }
        let mut entry = match archive.by_index(idx) {
            Ok(e) => e,
            Err(_) => continue,
        };
        if entry.is_dir() || entry.size() > MAX_IMG_BYTES {
            continue;
        }
        // Небезопасное имя (../, абсолютный путь) — пропускаем запись.
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        if enclosed.components().any(|c| c.as_os_str() == "__MACOSX") {
            continue;
        }
        let Some(file_name) = enclosed.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if file_name.starts_with('.') {
            continue;
        }
        let Some(ext) = safe_ext(file_name) else {
            continue;
        };

        let n = urls.len() + 1; // считаются только принятые файлы
        let name = format!("{}.{}", n, ext);
        let out_path = format!("{}/{}", dir, name);
        let mut out = File::create(&out_path).map_err(|e| e.to_string())?;
        // Ограничение реального объёма (заявленный size в заголовке можно подделать).
        io::copy(&mut (&mut entry).take(MAX_IMG_BYTES), &mut out).map_err(|e| e.to_string())?;

        urls.push(format!(
            "/assets/photo/slider/{}/{}/{}",
            user_id, stamp, name
        ));
    }

    if urls.is_empty() {
        let _ = fs::remove_dir_all(&dir);
        return Err("в архиве нет подходящих изображений (jpg, png, webp, gif)".to_string());
    }
    Ok(urls)
}

// ───────────────────────── слайдер ─────────────────────────

pub async fn get_creat_slider(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return Redirect::to("/account/login").into_response(),
        Err(Some(err)) => {
            return fail(
                &templates,
                "creat_photo",
                StatusCode::INTERNAL_SERVER_ERROR,
                &err,
            );
        }
    };

    let products = match user_products(i.pool.clone(), t.id).await {
        Ok(p) => p,
        Err(e) => {
            return fail(
                &templates,
                "creat_photo",
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("{:?}", e),
            );
        }
    };
    let collection = match zip_collection(i.pool.clone(), t.id).await {
        Ok(c) => c,
        Err(e) => {
            return fail(
                &templates,
                "creat_photo",
                StatusCode::INTERNAL_SERVER_ERROR,
                &e.unwrap_or_default(),
            );
        }
    };

    let mut context = Context::new();
    context.insert("t", &t);
    context.insert("products", &products);
    context.insert("collection", &collection);
    render(&templates, "creat_photo", &context, StatusCode::OK)
}

pub async fn post_creat_slider(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    axum_extra::extract::Form(f): axum_extra::extract::Form<FormSlider>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return no_auth(&templates, "creat_photo"),
        Err(Some(err)) => {
            return fail(
                &templates,
                "creat_photo",
                StatusCode::INTERNAL_SERVER_ERROR,
                &err,
            );
        }
    };

    // Продукт должен принадлежать пользователю (защита от IDOR).
    match owns_product(&i, t.id, f.to_product).await {
        Ok(true) => {}
        Ok(false) => {
            return fail(
                &templates,
                "creat_photo",
                StatusCode::FORBIDDEN,
                "продукт не найден",
            );
        }
        Err(e) => {
            return fail(
                &templates,
                "creat_photo",
                StatusCode::INTERNAL_SERVER_ERROR,
                &e,
            );
        }
    }

    if f.on_off.len() != f.img.len() {
        return fail(
            &templates,
            "creat_photo",
            StatusCode::BAD_REQUEST,
            "некорректная форма",
        );
    }

    // Картинки можно брать только из каталога пользователя
    // (новый формат — по id, старый — по email).
    let prefixes = [
        format!("/assets/photo/slider/{}/", t.id),
        format!("/assets/photo/slider/{}/", t.email),
    ];

    // title / description фильтруются по тому же индексу, что и img,
    // иначе после снятия галочки подписи съезжают относительно картинок.
    let mut path: Vec<String> = Vec::new();
    let mut title: Vec<String> = Vec::new();
    let mut description: Vec<String> = Vec::new();

    for (idx, (on, img)) in f.on_off.iter().zip(f.img.iter()).enumerate() {
        if on != "1" {
            continue;
        }
        if !img_path_ok(img, &prefixes) {
            return fail(
                &templates,
                "creat_photo",
                StatusCode::BAD_REQUEST,
                "недопустимый путь к картинке",
            );
        }
        if path.len() >= MAX_SLIDES {
            break;
        }
        path.push(img.clone());
        title.push(clip(
            f.title.get(idx).map(String::as_str).unwrap_or(""),
            MAX_TITLE_CHARS,
        ));
        description.push(clip(
            f.description.get(idx).map(String::as_str).unwrap_or(""),
            MAX_DESC_CHARS,
        ));
    }

    let vec_p = serde_json::to_value(&path).unwrap_or_default();
    let vec_t = serde_json::to_value(&title).unwrap_or_default();
    let vec_d = serde_json::to_value(&description).unwrap_or_default();

    let pg = match i.pool.get().await {
        Ok(pg) => pg,
        Err(e) => {
            return fail(
                &templates,
                "creat_photo",
                StatusCode::INTERNAL_SERVER_ERROR,
                &e.to_string(),
            );
        }
    };
    if let Err(e) = pg
        .execute(
            "INSERT INTO slider (user_id, to_product, title, description, img, created_at) \
             VALUES ($1,$2,$3,$4,$5,now())",
            &[&t.id, &f.to_product, &vec_t, &vec_d, &vec_p],
        )
        .await
    {
        return fail(
            &templates,
            "creat_photo",
            StatusCode::INTERNAL_SERVER_ERROR,
            &e.to_string(),
        );
    }

    Redirect::to(&format!("/products/detail/{}", f.to_product)).into_response()
}

// ───────────────────────── zip-коллекция ─────────────────────────

pub async fn post_collections_zip(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    mut multipart: Multipart,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return no_auth(&templates, "photo"),
        Err(Some(err)) => {
            return fail(&templates, "photo", StatusCode::INTERNAL_SERVER_ERROR, &err);
        }
    };

    // ── разбор multipart: файл + необязательное поле to_product ──
    let mut zip_data: Option<Vec<u8>> = None;
    let mut to_product: Option<i32> = None;

    loop {
        let field = match multipart.next_field().await {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(e) => return fail(&templates, "photo", StatusCode::BAD_REQUEST, &e.to_string()),
        };
        let has_file = field.file_name().is_some();
        let name = field.name().map(str::to_owned);

        if has_file {
            if zip_data.is_some() {
                continue; // берём только первый файл
            }
            match field.bytes().await {
                Ok(b) if b.is_empty() => {} // пустой input type=file
                Ok(b) if b.len() > MAX_ZIP_BYTES => {
                    return fail(
                        &templates,
                        "photo",
                        StatusCode::PAYLOAD_TOO_LARGE,
                        "архив слишком большой",
                    );
                }
                Ok(b) => zip_data = Some(b.to_vec()),
                Err(e) => {
                    return fail(&templates, "photo", StatusCode::BAD_REQUEST, &e.to_string());
                }
            }
        } else if name.as_deref() == Some("to_product") {
            to_product = field
                .text()
                .await
                .ok()
                .and_then(|txt| txt.trim().parse::<i32>().ok());
        }
    }

    let Some(data) = zip_data else {
        return fail(
            &templates,
            "photo",
            StatusCode::BAD_REQUEST,
            "файл не выбран",
        );
    };

    let to_product = match to_product {
        Some(p) => match owns_product(&i, t.id, p).await {
            Ok(true) => p,
            Ok(false) => {
                return fail(
                    &templates,
                    "photo_zip",
                    StatusCode::FORBIDDEN,
                    "продукт не найден",
                );
            }
            Err(e) => {
                return fail(
                    &templates,
                    "photo_zip",
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &e,
                );
            }
        },
        None => {
            return fail(
                &templates,
                "photo_zip",
                StatusCode::BAD_REQUEST,
                "выберите продукт",
            );
        }
    };

    // ── распаковка в blocking-пуле ──
    let uid = t.id;
    let urls = match tokio::task::spawn_blocking(move || extract_zip(data, uid)).await {
        Ok(Ok(urls)) => urls,
        Ok(Err(msg)) => return fail(&templates, "photo", StatusCode::BAD_REQUEST, &msg),
        Err(e) => {
            return fail(
                &templates,
                "photo",
                StatusCode::INTERNAL_SERVER_ERROR,
                &e.to_string(),
            );
        }
    };

    let json_img = serde_json::to_value(&urls).unwrap_or_default();
    if let Err(e) = insert_collection(i.pool.clone(), t.id, to_product, json_img).await {
        return fail(
            &templates,
            "photo",
            StatusCode::INTERNAL_SERVER_ERROR,
            &e.unwrap_or_default(),
        );
    }

    Redirect::to("/collections").into_response()
}
pub async fn get_photo_zip(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return Redirect::to("/account/login").into_response(),
        Err(Some(err)) => {
            return fail(
                &templates,
                "photo_zip",
                StatusCode::INTERNAL_SERVER_ERROR,
                &err,
            );
        }
    };
    let products = match user_products(i.pool.clone(), t.id).await {
        Ok(p) => p,
        Err(e) => {
            return fail(
                &templates,
                "photo_zip",
                StatusCode::INTERNAL_SERVER_ERROR,
                &e.unwrap_or_default(),
            );
        }
    };
    let mut context = Context::new();
    context.insert("t", &t);
    context.insert("products", &products);
    render(&templates, "photo_zip", &context, StatusCode::OK)
}

// ───────────────────────── фото профиля ─────────────────────────

pub async fn get_photo(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return Redirect::to("/account/login").into_response(),
        // Порядок аргументов add_msg: (текст, уровень, url).
        // В исходнике url и уровень были перепутаны.
        Err(Some(err)) => {
            return add_msg(err, "danger".to_string(), "/account/login".to_string())
                .await
                .into_response();
        }
    };

    let mut context = Context::new();
    context.insert("t", &t);
    render(&templates, "photo", &context, StatusCode::OK)
}

pub async fn post_photo_user(
    headers: HeaderMap,
    State(i): State<Arc<AuthRedis>>,
    Extension(templates): Extension<Templates>,
    mut multipart: Multipart,
) -> Response {
    let t = match i.ctx(headers).await {
        Ok(Some(t)) => t,
        Ok(None) | Err(None) => return no_auth(&templates, "photo"),
        Err(Some(err)) => {
            return fail(&templates, "photo", StatusCode::INTERNAL_SERVER_ERROR, &err);
        }
    };

    // ── берём первый подходящий файл ──
    let mut picked: Option<(Vec<u8>, &'static str)> = None;
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(e) => return fail(&templates, "photo", StatusCode::BAD_REQUEST, &e.to_string()),
        };
        let Some(ext) = field.file_name().and_then(safe_ext) else {
            continue;
        };
        if picked.is_some() {
            continue;
        }
        match field.bytes().await {
            Ok(b) if b.is_empty() => {}
            Ok(b) if b.len() > MAX_AVATAR_BYTES => {
                return fail(
                    &templates,
                    "photo",
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "файл слишком большой",
                );
            }
            Ok(b) => picked = Some((b.to_vec(), ext)),
            Err(e) => return fail(&templates, "photo", StatusCode::BAD_REQUEST, &e.to_string()),
        }
    }
    let Some((data, ext)) = picked else {
        return fail(
            &templates,
            "photo",
            StatusCode::BAD_REQUEST,
            "выберите изображение (jpg, png, webp, gif)",
        );
    };

    // ── сначала пишем новый файл, старый удаляем только после успешного UPDATE ──
    let dir = format!("./static/assets/photo/user/{}", t.id);
    if let Err(e) = tokio::fs::create_dir_all(&dir).await {
        return fail(
            &templates,
            "photo",
            StatusCode::INTERNAL_SERVER_ERROR,
            &e.to_string(),
        );
    }
    let file_name = format!("{}.{}", Utc::now().format("%d%m%Y%H%M%S%3f"), ext);
    if let Err(e) = tokio::fs::write(format!("{}/{}", dir, file_name), &data).await {
        return fail(
            &templates,
            "photo",
            StatusCode::INTERNAL_SERVER_ERROR,
            &e.to_string(),
        );
    }

    let save_path = format!("/assets/photo/user/{}/{}", t.id, file_name);
    let pg = match i.pool.get().await {
        Ok(pg) => pg,
        Err(e) => {
            return fail(
                &templates,
                "photo",
                StatusCode::INTERNAL_SERVER_ERROR,
                &e.to_string(),
            );
        }
    };
    if let Err(e) = pg
        .execute(
            "UPDATE users SET img=$2, updated_at=now() WHERE id=$1",
            &[&t.id, &save_path],
        )
        .await
    {
        let _ = tokio::fs::remove_file(format!("{}/{}", dir, file_name)).await;
        return fail(
            &templates,
            "photo",
            StatusCode::INTERNAL_SERVER_ERROR,
            &e.to_string(),
        );
    }

    // Удаляем прежние файлы пользователя, кроме только что сохранённого.
    if let Ok(mut rd) = tokio::fs::read_dir(&dir).await {
        while let Ok(Some(entry)) = rd.next_entry().await {
            if entry.file_name().to_string_lossy().as_ref() != file_name.as_str() {
                let _ = tokio::fs::remove_file(entry.path()).await;
            }
        }
    }

    // Имя пользователя кодируется: не-ASCII в Location иначе приводит к панике в Redirect::to.
    Redirect::to(&format!("/account/user/{}", pct(&t.username))).into_response()
}
