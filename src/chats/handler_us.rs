use axum::{
    Extension,
    extract::State,
    extract::ws::{Message, WebSocket, WebSocketUpgrade},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
};
use futures::{SinkExt, StreamExt};
use std::sync::Arc;
use tera::Context;
use tokio::{
    sync::{broadcast, mpsc},
    task::JoinHandle,
};

use crate::{
    chats::models::{Msg, UserChat},
    chats::repository::all_public,
    chats::views::{insert_came_out, insert_joined, insert_msg_pch},
    common::Templates,
};

struct UserHold {
    state: Arc<UserChat>,
    name: String,
}
impl Drop for UserHold {
    fn drop(&mut self) {
        self.state.user_set.remove(&self.name);
    }
}
struct AbortOnDrop(JoinHandle<()>);
impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn text_msg(id: impl ToString, txt: impl Into<String>) -> Message {
    let msg = Msg {
        id: id.to_string(),
        txt: txt.into(),
    };
    Message::Text(serde_json::to_string(&msg).unwrap_or_default().into())
}

async fn ws_handler(stream: WebSocket, state: Arc<UserChat>, headers: HeaderMap) {
    let (mut sender, mut receiver) = stream.split();

    let i = match state.ctx(headers).await {
        Ok(Some(u)) if u.id > 0 && !u.username.trim().is_empty() => u,
        _ => {
            let _ = sender.send(text_msg("", "unauthorized")).await;
            return;
        }
    };

    let username = i.username.trim().to_string();
    if !state.user_set.insert(username.clone()) {
        let _ = sender.send(text_msg(i.id, "Username already taken.")).await;
        return;
    }
    let _hold = UserHold {
        state: state.clone(),
        name: username.clone(),
    };

    // рукопожатие: первый Text-кадр; служебные кадры игнорируем, а не обрываем цикл
    let mut handshake = false;
    while let Some(Ok(message)) = receiver.next().await {
        if matches!(message, Message::Text(_)) {
            handshake = true;
            break;
        }
    }
    if !handshake {
        return;
    }

    let mut rx = state.tx.subscribe();
    let user_id = i.id;

    let joined = format!("{username} joined..");
    let _ = state.tx.send(
        serde_json::to_string(&Msg {
            id: user_id.to_string(),
            txt: joined.clone(),
        })
        .unwrap_or_default(),
    );
    let _ = insert_joined(state.pool.clone(), user_id, Some(joined)).await;

    let mut send_task = AbortOnDrop(tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(msg) => {
                    if sender.send(Message::Text(msg.into())).await.is_err() {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    }));

    // FIX: один писатель в БД через mpsc — цикл чтения сокета не ждёт INSERT
    let (db_tx, mut db_rx) = mpsc::unbounded_channel::<String>();
    let pool = state.pool.clone();
    let db_task = AbortOnDrop(tokio::spawn(async move {
        while let Some(txt) = db_rx.recv().await {
            let _ = insert_msg_pch(pool.clone(), user_id, Some(txt)).await;
        }
    }));

    let tx = state.tx.clone();
    let name = username.clone();
    let mut recv_task = AbortOnDrop(tokio::spawn(async move {
        while let Some(Ok(message)) = receiver.next().await {
            let Message::Text(text) = message else {
                continue;
            };
            let txt = format!("{name}: {text}");
            let s = serde_json::to_string(&Msg {
                id: user_id.to_string(),
                txt: txt.clone(),
            })
            .unwrap_or_default();
            let _ = tx.send(s);
            let _ = db_tx.send(txt);
        }
    }));

    tokio::select! {
        _ = &mut send_task.0 => {}
        _ = &mut recv_task.0 => {}
    }
    send_task.0.abort();
    recv_task.0.abort();
    let _ = (&mut send_task.0).await;
    let _ = (&mut recv_task.0).await;
    drop(db_task); // дождётся хвост очереди и завершится (db_tx уже dropped)

    let left = format!("{username} left.");
    let _ = state.tx.send(
        serde_json::to_string(&Msg {
            id: user_id.to_string(),
            txt: left.clone(),
        })
        .unwrap_or_default(),
    );
    let _ = insert_came_out(state.pool.clone(), user_id, Some(left)).await;
}

pub async fn us_router(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(state): State<Arc<UserChat>>,
) -> Response {
    match state.ctx(headers.clone()).await {
        Ok(Some(u)) if u.id > 0 && !u.username.trim().is_empty() => {}
        _ => return StatusCode::UNAUTHORIZED.into_response(),
    }
    ws.on_upgrade(move |socket| ws_handler(socket, state, headers))
}

pub async fn chat_user(
    State(state): State<Arc<UserChat>>,
    headers: HeaderMap,
    Extension(templates): Extension<Templates>,
) -> Response {
    let i = match state.ctx(headers).await {
        Ok(Some(u)) if u.id > 0 && !u.username.trim().is_empty() => u,
        _ => return Redirect::to("/account/login").into_response(),
    };
    let all = match all_public(state.pool.clone()).await {
        Ok(rows) => rows,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let mut context = Context::new();
    context.insert("id", &i.id);
    context.insert("name", &i.username);
    context.insert("all", &all);
    match templates.render("public", &context) {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
