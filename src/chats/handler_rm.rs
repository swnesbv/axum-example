use std::sync::Arc;

use axum::{
    extract::ws::{Message, WebSocket, WebSocketUpgrade},
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
    Extension,
};
use futures::{SinkExt, StreamExt};
use tokio::{
    sync::{broadcast::error::RecvError, mpsc},
    task::JoinHandle,
};
use tera::Context;

use crate::{
    auth::models::AuToken,
    chats::models::{Connect, Msg, RoomChat},
    chats::repository::{ssc_dialogue, to_dialogue, to_room},
    chats::views::{dialogue_came_out, dialogue_joined, insert_msg_room},
    common::Templates,
};

fn msg_json(id: i32, txt: impl Into<String>) -> String {
    serde_json::to_string(&Msg {
        id: id.to_string(),
        txt: txt.into(),
    })
    .unwrap_or_else(|_| r#"{"id":"","txt":"encode error"}"#.to_string())
}

fn is_user(user: &AuToken) -> bool {
    user.id > 0 && !user.username.trim().is_empty()
}

fn reject_text(rej: &RoomReject) -> &'static str {
    match rej {
        RoomReject::Login => "unauthorized",
        RoomReject::Forbidden => "forbidden",
        RoomReject::NotFound => "dialogue not found",
        RoomReject::Internal(_) => "internal",
    }
}

/// Логин, участник диалога и сбой Redis/БД — разные ответы.
async fn access(
    state: &RoomChat,
    headers: &HeaderMap,
    c_int: &str,
) -> Result<AuToken, RoomReject> {
    let user = match state.ctx(headers.clone()).await {
        Ok(Some(user)) if is_user(&user) => user,
        Ok(_) => return Err(RoomReject::Login),
        Err(Some(msg)) => return Err(RoomReject::Internal(msg)),
        Err(None) => return Err(RoomReject::Internal("auth backend".into())),
    };

    let who = match to_dialogue(state.pool.clone(), c_int.to_owned()).await {
        Ok(who) => who,
        Err(err) if err == "dialogue not found" => return Err(RoomReject::NotFound),
        Err(err) => return Err(RoomReject::Internal(err)),
    };
    let Some(peer) = who.to_user else {
        return Err(RoomReject::Forbidden);
    };
    if user.id != who.user_id && user.id != peer {
        return Err(RoomReject::Forbidden);
    }
    Ok(user)
}

/// Снимает ник, даже если обработчик оборвали после insert в `user_set`.
struct RoomHold {
    state: Arc<RoomChat>,
    channel: String,
    name: String,
}

impl Drop for RoomHold {
    fn drop(&mut self) {
        let remove_room = {
            let Some(room) = self.state.rooms.get(&self.channel) else {
                return;
            };
            room.user_set.remove(&self.name);
            room.user_set.is_empty()
        };
        if remove_room {
            self.state
                .rooms
                .remove_if(&self.channel, |_, r| r.user_set.is_empty());
        }
    }
}

/// Drop JoinHandle в tokio не отменяет задачу. Без abort ник можно было
/// снять, а цикл сокета продолжал бы писать в комнату.
struct AbortOnDrop(JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub async fn ws_handler(
    c_int: String,
    headers: HeaderMap,
    stream: WebSocket,
    state: Arc<RoomChat>,
) {
    let (mut sender, mut receiver) = stream.split();

    let i = match access(&state, &headers, &c_int).await {
        Ok(user) => user,
        Err(rej) => {
            let _ = sender
                .send(Message::Text(msg_json(0, reject_text(&rej)).into()))
                .await;
            return;
        }
    };

    // Первое текстовое сообщение — сигнал готовности.
    // username/channel из JSON не используются: имя из сессии, комната из пути.
    let mut ready = false;
    while let Some(Ok(message)) = receiver.next().await {
        let Message::Text(raw) = message else {
            continue;
        };
        if serde_json::from_str::<Connect>(raw.as_str()).is_err() {
            let _ = sender
                .send(Message::Text(
                    msg_json(i.id, "Failed to parse connect message").into(),
                ))
                .await;
            return;
        }
        ready = true;
        break;
    }
    if !ready {
        return;
    }

    let username = i.username.trim().to_string();
    let channel = c_int.clone();
    let tx = {
        let room = state.rooms.entry(channel.clone()).or_default();
        if room.user_set.insert(username.clone()) {
            Some(room.tx.clone())
        } else {
            None
        }
    };
    let Some(tx) = tx else {
        let _ = sender
            .send(Message::Text(msg_json(i.id, "Username already taken.").into()))
            .await;
        return;
    };
    // Guard сразу после insert и до любого await.
    let hold = RoomHold {
        state: state.clone(),
        channel: channel.clone(),
        name: username.clone(),
    };

    let mut rx = tx.subscribe();
    let mut send_task = AbortOnDrop(tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(msg) => {
                    if sender.send(Message::Text(msg.into())).await.is_err() {
                        break;
                    }
                }
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            }
        }
    }));

    let join_txt = format!("{username} joined..!");
    let _ = tx.send(msg_json(i.id, join_txt.clone()));
    // До чтения кадров: в истории joined раньше сообщений этой сессии.
    let _ = dialogue_joined(state.pool.clone(), i.id, Some(join_txt), c_int.clone()).await;

    // Один писатель в БД, порядок тот же, что у broadcast. Цикл сокета его не ждёт.
    let (db_tx, mut db_rx) = mpsc::unbounded_channel::<String>();
    let pool = state.pool.clone();
    let uid = i.id;
    let room = c_int.clone();
    tokio::spawn(async move {
        while let Some(txt) = db_rx.recv().await {
            let _ = insert_msg_room(pool.clone(), uid, Some(txt), room.clone()).await;
        }
    });

    let name = username.clone();
    let tx_recv = tx.clone();
    let mut recv_task = AbortOnDrop(tokio::spawn(async move {
        // FIX (A7): не-текстовые кадры (Binary/Ping/Pong) пропускаем,
        // а не завершаем цикл — иначе клиента «выкидывало» из чата.
        while let Some(Ok(message)) = receiver.next().await {
            let Message::Text(text) = message else { continue };
            let txt = format!("{name}: {text}");
            let _ = tx_recv.send(msg_json(uid, txt.clone()));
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

    let left = format!("{username} left.");
    let _ = tx.send(msg_json(i.id, left.clone()));
    // Ник свободен до INSERT. Иначе повторный join упирается в "already taken".
    drop(hold);
    let _ = dialogue_came_out(state.pool.clone(), i.id, Some(left), c_int).await;
}

pub async fn rm_router(
    ws: WebSocketUpgrade,
    Path(c_int): Path<String>,
    headers: HeaderMap,
    State(state): State<Arc<RoomChat>>,
) -> Response {
    if let Err(rej) = access(&state, &headers, &c_int).await {
        return match rej {
            // На upgrade редирект бесполезен: браузер его не покажет.
            RoomReject::Login => (StatusCode::UNAUTHORIZED, "unauthorized").into_response(),
            other => other.into_response(),
        };
    }

    ws.on_upgrade(move |socket| ws_handler(c_int, headers, socket, state))
}

pub enum RoomReject {
    Login,
    Forbidden,
    NotFound,
    Internal(String),
}

impl IntoResponse for RoomReject {
    fn into_response(self) -> Response {
        match self {
            RoomReject::Login => Redirect::to("/account/login").into_response(),
            RoomReject::Forbidden => (StatusCode::FORBIDDEN, "forbidden").into_response(),
            RoomReject::NotFound => {
                (StatusCode::NOT_FOUND, "dialogue not found").into_response()
            }
            RoomReject::Internal(msg) => {
                (StatusCode::INTERNAL_SERVER_ERROR, msg).into_response()
            }
        }
    }
}

pub async fn chat_room(
    Path(c_int): Path<String>,
    State(state): State<Arc<RoomChat>>,
    headers: HeaderMap,
    Extension(templates): Extension<Templates>,
) -> Result<Html<String>, RoomReject> {
    let i = access(&state, &headers, &c_int).await?;

    let all = to_room(state.pool.clone(), c_int.clone())
        .await
        .map_err(|e| RoomReject::Internal(e.unwrap_or_else(|| "room history".into())))?;
    let ssc = ssc_dialogue(state.pool.clone(), i.id)
        .await
        .map_err(|e| RoomReject::Internal(e.unwrap_or_else(|| "dialogue list".into())))?;

    let mut context = Context::new();
    context.insert("c_int", &c_int);
    context.insert("id", &i.id);
    context.insert("name", &i.username);
    context.insert("all", &all);
    context.insert("ssc", &ssc);

    match templates.render("room", &context) {
        Ok(html) => Ok(Html(html)),
        Err(err) => Err(RoomReject::Internal(err.to_string())),
    }
}