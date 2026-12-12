use std::sync::Arc;
use axum::{
    extract::ws::{Message, WebSocket, WebSocketUpgrade},
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
    Extension,
};
use futures::{SinkExt, StreamExt};
use tokio::sync::broadcast;
use tera::Context;

use crate::{
    chats::models::{Msg, UserChat},
    chats::repository::all_public,
    chats::views::{insert_came_out, insert_joined, insert_msg_pch},
    common::Templates,
};

/// Снимает ник с `user_set`, даже если обработчик вышел по ошибке или оборвался.
struct UserHold {
    state: Arc<UserChat>,
    name: String,
}
impl Drop for UserHold {
    fn drop(&mut self) {
        self.state.user_set.remove(&self.name);
    }
}

fn check_username(state: &UserChat, string: &mut String, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() {
        return false;
    }
    if state.user_set.insert(name.to_owned()) {
        string.push_str(name);
        true
    } else {
        false
    }
}

fn text_msg(id: impl ToString, txt: impl Into<String>) -> Message {
    let msg = Msg {
        id: id.to_string(),
        txt: txt.into(),
    };
    Message::Text(serde_json::to_string(&msg).unwrap().into())
}

async fn ws_handler(stream: WebSocket, state: Arc<UserChat>, headers: HeaderMap) {
    let (mut sender, mut receiver) = stream.split();

    // Сессия раньше, чем место в user_set. Иначе ник остаётся занят навсегда.
    let i = match state.ctx(headers).await {
        Ok(Some(user)) if user.id > 0 && !user.username.trim().is_empty() => user,
        _ => {
            let _ = sender.send(text_msg("", "unauthorized")).await;
            return;
        }
    };

    // Имя только из токена, не из первого кадра клиента.
    let mut username = String::new();
    if !check_username(&state, &mut username, &i.username) {
        let _ = sender
            .send(text_msg(i.id, "Username already taken."))
            .await;
        return;
    }
    let _hold = UserHold {
        state: state.clone(),
        name: username.clone(),
    };

    // Страница на onopen шлёт введённый текст. Это рукопожатие, не сообщение чата.
    let mut handshake = false;
    while let Some(Ok(message)) = receiver.next().await {
        if let Message::Text(_) = message {
            handshake = true;
            break;
        }
    }
    if !handshake {
        return;
    }

    let mut rx = state.tx.subscribe();
    let user_id = i.id;

    // joined..
    let t = Msg {
        id: user_id.to_string(),
        txt: format!("{username} joined.."),
    };
    let s = serde_json::to_string(&t).unwrap();
    let _ = state.tx.send(s);
    let _ = insert_joined(state.pool.clone(), user_id, Some(t.txt)).await;

    let mut send_task = tokio::spawn(async move {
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
    });

    // text..
    let tx = state.tx.clone();
    let name = username.clone();
    let duplicate = state.clone();
    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(Message::Text(text))) = receiver.next().await {
            let t = Msg {
                id: user_id.to_string(),
                txt: format!("{name}: {text}"),
            };
            let s = serde_json::to_string(&t).unwrap();
            let _ = tx.send(s);
            let _ = insert_msg_pch(duplicate.pool.clone(), user_id, Some(t.txt)).await;
        }
    });

    tokio::select! {
        _ = &mut send_task => { recv_task.abort(); let _ = recv_task.await; }
        _ = &mut recv_task => { send_task.abort(); let _ = send_task.await; }
    }

    // out.. тот же JSON, что и у остальных кадров: {id, txt}
    let t = Msg {
        id: user_id.to_string(),
        txt: format!("{username} left."),
    };
    let s = serde_json::to_string(&t).unwrap();
    let _ = state.tx.send(s);
    let _ = insert_came_out(state.pool.clone(), user_id, Some(t.txt)).await;
}

pub async fn us_router(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(state): State<Arc<UserChat>>,
) -> Response {
    match state.ctx(headers.clone()).await {
        Ok(Some(user)) if user.id > 0 && !user.username.trim().is_empty() => {}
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
        Ok(Some(user)) if user.id > 0 && !user.username.trim().is_empty() => user,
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