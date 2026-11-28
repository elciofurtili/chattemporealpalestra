use std::sync::Arc;

use axum::{
    extract::{
        Path, Query, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    response::Response,
};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast::error::RecvError;

use crate::{
    protocol::{ServerMessage, SpeakerCommand, SpectatorCommand},
    state::{AppState, ClientRole, Room, RoomSignal},
};

#[derive(Debug, Deserialize)]
pub struct SpectatorQuery {
    pub token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SpeakerQuery {
    pub key: Option<String>,
}

struct ConnectionGuard {
    room: Arc<Room>,
    role: ClientRole,
}

impl ConnectionGuard {
    fn new(room: Arc<Room>, role: ClientRole) -> Self {
        room.register_connection(role);
        Self { room, role }
    }
}

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.room.unregister_connection(self.role);
    }
}

pub async fn ws_spectator(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
    Query(query): Query<SpectatorQuery>,
) -> Response {
    ws.on_upgrade(move |socket| handle_spectator(socket, state, code, query.token))
}

pub async fn ws_speaker(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
    Query(query): Query<SpeakerQuery>,
) -> Response {
    ws.on_upgrade(move |socket| handle_speaker(socket, state, code, query.key))
}

pub async fn ws_screen(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> Response {
    ws.on_upgrade(move |socket| handle_screen(socket, state, code))
}

async fn send_json<T: Serialize>(socket: &mut WebSocket, msg: &ServerMessage<T>) -> bool {
    let Ok(text) = serde_json::to_string(msg) else {
        return false;
    };
    socket.send(Message::Text(text.into())).await.is_ok()
}

async fn send_error_and_close(mut socket: WebSocket, message: &str) {
    let err: ServerMessage<()> = ServerMessage::Error {
        message: message.to_string(),
    };
    let _ = send_json(&mut socket, &err).await;
    let _ = socket.send(Message::Close(None)).await;
}

async fn send_closed_and_close(mut socket: WebSocket) {
    let closed: ServerMessage<()> = ServerMessage::RoomClosed {
        message: "A palestra foi encerrada e todos os dados da sala foram apagados da memória."
            .to_string(),
    };
    let _ = send_json(&mut socket, &closed).await;
    let _ = socket.send(Message::Close(None)).await;
}

async fn handle_spectator(
    mut socket: WebSocket,
    state: Arc<AppState>,
    code: String,
    token: Option<String>,
) {
    let Some(room) = state.get_room(&code) else {
        send_error_and_close(socket, "Sala não encontrada ou já encerrada.").await;
        return;
    };
    if room.is_closed() {
        send_closed_and_close(socket).await;
        return;
    }

    let clean_token = token
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty() && t.len() <= 80);
    let mut rx = room.subscribe();
    let _guard = ConnectionGuard::new(room.clone(), ClientRole::Spectator);

    let initial = ServerMessage::State {
        data: room.spectator_view(clean_token.as_deref()),
    };
    if !send_json(&mut socket, &initial).await {
        return;
    }

    loop {
        tokio::select! {
            signal = rx.recv() => {
                match signal {
                    Ok(RoomSignal::StateUpdated) | Err(RecvError::Lagged(_)) => {
                        let msg = ServerMessage::State {
                            data: room.spectator_view(clean_token.as_deref()),
                        };
                        if !send_json(&mut socket, &msg).await {
                            break;
                        }
                    }
                    Ok(RoomSignal::RoomClosed) | Err(RecvError::Closed) => {
                        send_closed_and_close(socket).await;
                        break;
                    }
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        match serde_json::from_str::<SpectatorCommand>(&text) {
                            Ok(SpectatorCommand::SubmitQuestion { author_name, text: body, show_name }) => {
                                match room.submit_question(author_name, body, show_name, clean_token.clone()) {
                                    Ok(question_id) => {
                                        let ack: ServerMessage<()> = ServerMessage::QuestionAccepted { question_id };
                                        if !send_json(&mut socket, &ack).await {
                                            break;
                                        }
                                    }
                                    Err(err) => {
                                        let err_msg: ServerMessage<()> = ServerMessage::Error { message: err };
                                        if !send_json(&mut socket, &err_msg).await {
                                            break;
                                        }
                                    }
                                }
                            }
                            Ok(SpectatorCommand::Ping) => {
                                let pong: ServerMessage<()> = ServerMessage::Pong;
                                if !send_json(&mut socket, &pong).await {
                                    break;
                                }
                            }
                            Err(_) => {
                                let err_msg: ServerMessage<()> = ServerMessage::Error {
                                    message: "Comando inválido enviado pelo cliente.".into(),
                                };
                                if !send_json(&mut socket, &err_msg).await {
                                    break;
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    Some(Ok(_)) => {}
                }
            }
        }
    }
}

async fn handle_speaker(
    mut socket: WebSocket,
    state: Arc<AppState>,
    code: String,
    key: Option<String>,
) {
    let Some(room) = state.get_room(&code) else {
        send_error_and_close(socket, "Sala não encontrada ou já encerrada.").await;
        return;
    };
    if room.is_closed() {
        send_closed_and_close(socket).await;
        return;
    }

    let provided_key = key.unwrap_or_default();
    if !room.verify_speaker_key(&provided_key) {
        send_error_and_close(socket, "Chave do palestrante inválida.").await;
        return;
    }

    let mut rx = room.subscribe();
    let _guard = ConnectionGuard::new(room.clone(), ClientRole::Speaker);

    let initial = ServerMessage::State {
        data: room.speaker_view(),
    };
    if !send_json(&mut socket, &initial).await {
        return;
    }

    loop {
        tokio::select! {
            signal = rx.recv() => {
                match signal {
                    Ok(RoomSignal::StateUpdated) | Err(RecvError::Lagged(_)) => {
                        let msg = ServerMessage::State {
                            data: room.speaker_view(),
                        };
                        if !send_json(&mut socket, &msg).await {
                            break;
                        }
                    }
                    Ok(RoomSignal::RoomClosed) | Err(RecvError::Closed) => {
                        send_closed_and_close(socket).await;
                        break;
                    }
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        match serde_json::from_str::<SpeakerCommand>(&text) {
                            Ok(cmd) => {
                                let result = match cmd {
                                    SpeakerCommand::ActivateQuestion { question_id } => {
                                        room.activate_question(question_id)
                                    }
                                    SpeakerCommand::ActivateNext => room.activate_next(),
                                    SpeakerCommand::FinishQuestion => room.finish_active_question(),
                                    SpeakerCommand::FinishAndNext => room.finish_and_next(),
                                    SpeakerCommand::ReturnToQueue => room.return_active_to_queue(),
                                    SpeakerCommand::MoveQuestion { question_id, direction } => {
                                        room.move_question(question_id, direction)
                                    }
                                    SpeakerCommand::ReorderQueue { ordered_ids } => {
                                        room.reorder_queue(ordered_ids)
                                    }
                                    SpeakerCommand::CloseRoom { confirm_code } => {
                                        match state.close_room(&room.code, &confirm_code) {
                                            Ok(()) => {
                                                tracing::info!(code = %room.code, "Palestra encerrada e dados removidos da memória");
                                                Ok(())
                                            }
                                            Err(err) => Err(err),
                                        }
                                    }
                                    SpeakerCommand::Ping => {
                                        let pong: ServerMessage<()> = ServerMessage::Pong;
                                        if !send_json(&mut socket, &pong).await {
                                            break;
                                        }
                                        Ok(())
                                    }
                                };

                                if let Err(err) = result {
                                    let err_msg: ServerMessage<()> = ServerMessage::Error { message: err };
                                    if !send_json(&mut socket, &err_msg).await {
                                        break;
                                    }
                                }
                            }
                            Err(_) => {
                                let err_msg: ServerMessage<()> = ServerMessage::Error {
                                    message: "Comando do palestrante inválido.".into(),
                                };
                                if !send_json(&mut socket, &err_msg).await {
                                    break;
                                }
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    Some(Ok(_)) => {}
                }
            }
        }
    }
}

async fn handle_screen(mut socket: WebSocket, state: Arc<AppState>, code: String) {
    let Some(room) = state.get_room(&code) else {
        send_error_and_close(socket, "Sala não encontrada ou já encerrada.").await;
        return;
    };
    if room.is_closed() {
        send_closed_and_close(socket).await;
        return;
    }

    let mut rx = room.subscribe();
    let _guard = ConnectionGuard::new(room.clone(), ClientRole::Screen);

    let initial = ServerMessage::State {
        data: room.screen_view(),
    };
    if !send_json(&mut socket, &initial).await {
        return;
    }

    loop {
        tokio::select! {
            signal = rx.recv() => {
                match signal {
                    Ok(RoomSignal::StateUpdated) | Err(RecvError::Lagged(_)) => {
                        let msg = ServerMessage::State {
                            data: room.screen_view(),
                        };
                        if !send_json(&mut socket, &msg).await {
                            break;
                        }
                    }
                    Ok(RoomSignal::RoomClosed) | Err(RecvError::Closed) => {
                        send_closed_and_close(socket).await;
                        break;
                    }
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if text.contains("\"ping\"") {
                            let pong: ServerMessage<()> = ServerMessage::Pong;
                            if !send_json(&mut socket, &pong).await {
                                break;
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    Some(Ok(_)) => {}
                }
            }
        }
    }
}
