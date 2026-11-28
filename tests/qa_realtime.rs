use futures_util::{SinkExt, StreamExt};
use palestra_qa::{build_router, state::AppState};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};

async fn spawn_test_server() -> String {
    let state = AppState::new();
    let app = build_router(state);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("{addr}")
}

async fn recv_json<S>(stream: &mut S) -> Value
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    loop {
        let frame = tokio::time::timeout(std::time::Duration::from_secs(3), stream.next())
            .await
            .expect("timeout aguardando mensagem WebSocket")
            .expect("stream encerrado inesperadamente")
            .expect("erro no frame WebSocket");

        if let Message::Text(txt) = frame {
            return serde_json::from_str(&txt).unwrap();
        }
    }
}

async fn recv_state<S>(stream: &mut S) -> Value
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    loop {
        let msg = recv_json(stream).await;
        if msg["type"] == "state" {
            return msg["data"].clone();
        }
    }
}

async fn recv_type<S>(stream: &mut S, expected_type: &str) -> Value
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    loop {
        let msg = recv_json(stream).await;
        if msg["type"] == expected_type {
            return msg;
        }
    }
}

#[tokio::test]
async fn full_realtime_qa_lifecycle_and_ephemeral_cleanup() {
    let addr = spawn_test_server().await;
    let http = reqwest::Client::new();

    // 1. Palestrante cria a sala
    let create_res = http
        .post(format!("http://{addr}/api/rooms"))
        .json(&json!({
            "title": "Rust em Produção",
            "code": "RUST26",
            "speaker_key": "CHAVE123"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(create_res.status(), 201);
    let created: Value = create_res.json().await.unwrap();
    assert_eq!(created["code"], "RUST26");

    // 2. Conecta Palestrante, Telão e 2 Espectadores via WebSocket
    let (mut speaker_ws, _) =
        connect_async(format!("ws://{addr}/ws/speaker/RUST26?key=CHAVE123"))
            .await
            .unwrap();
    let (mut screen_ws, _) = connect_async(format!("ws://{addr}/ws/screen/RUST26"))
        .await
        .unwrap();
    let (mut spec_ana, _) =
        connect_async(format!("ws://{addr}/ws/spectator/RUST26?token=tok-ana"))
            .await
            .unwrap();
    let (mut spec_bob, _) =
        connect_async(format!("ws://{addr}/ws/spectator/RUST26?token=tok-bob"))
            .await
            .unwrap();

    // Estado inicial do telão não deve ter pergunta ativa
    let screen_init = recv_state(&mut screen_ws).await;
    assert!(screen_init["active_question"].is_null());

    // 3. Ana envia pergunta com nome visível; Bob envia com nome oculto
    spec_ana
        .send(Message::Text(
            json!({
                "type": "submit_question",
                "author_name": "Ana",
                "text": "Como funciona o borrow checker em async?",
                "show_name": true
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

    let ack_ana = recv_type(&mut spec_ana, "question_accepted").await;
    assert_eq!(ack_ana["type"], "question_accepted");

    spec_bob
        .send(Message::Text(
            json!({
                "type": "submit_question",
                "author_name": "Bob Secreto",
                "text": "Qual crate usar para WebSockets?",
                "show_name": false
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

    // Palestrante vê as duas perguntas pendentes na ordem de chegada
    let mut speaker_state = recv_state(&mut speaker_ws).await;
    while speaker_state["pending_questions"].as_array().unwrap().len() < 2 {
        speaker_state = recv_state(&mut speaker_ws).await;
    }
    let pending = speaker_state["pending_questions"].as_array().unwrap();
    assert_eq!(pending[0]["author_name"], "Ana");
    assert_eq!(pending[1]["author_name"], "Bob Secreto");
    let q_ana_id = pending[0]["id"].as_str().unwrap().to_string();
    let q_bob_id = pending[1]["id"].as_str().unwrap().to_string();

    // 4. Palestrante move a pergunta do Bob para o topo da fila
    speaker_ws
        .send(Message::Text(
            json!({
                "type": "move_question",
                "question_id": q_bob_id,
                "direction": "top"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

    speaker_state = recv_state(&mut speaker_ws).await;
    assert_eq!(
        speaker_state["pending_questions"][0]["id"].as_str().unwrap(),
        q_bob_id
    );

    // 5. Palestrante abre a próxima pergunta da fila (Bob, show_name = false)
    speaker_ws
        .send(Message::Text(json!({ "type": "activate_next" }).to_string().into()))
        .await
        .unwrap();

    let mut screen_state = recv_state(&mut screen_ws).await;
    while screen_state["active_question"].is_null() {
        screen_state = recv_state(&mut screen_ws).await;
    }
    assert_eq!(
        screen_state["active_question"]["text"],
        "Qual crate usar para WebSockets?"
    );
    // Privacidade: nome NÃO pode aparecer nem no JSON do telão quando show_name = false
    assert!(screen_state["active_question"]["author_name"].is_null());

    // 6. Palestrante finaliza a pergunta ativa
    speaker_ws
        .send(Message::Text(
            json!({ "type": "finish_question" }).to_string().into(),
        ))
        .await
        .unwrap();

    screen_state = recv_state(&mut screen_ws).await;
    while !screen_state["active_question"].is_null() {
        screen_state = recv_state(&mut screen_ws).await;
    }

    // 7. Palestrante abre a pergunta da Ana (show_name = true)
    speaker_ws
        .send(Message::Text(
            json!({ "type": "activate_question", "question_id": q_ana_id })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    screen_state = recv_state(&mut screen_ws).await;
    while screen_state["active_question"].is_null() {
        screen_state = recv_state(&mut screen_ws).await;
    }
    assert_eq!(screen_state["active_question"]["author_name"], "Ana");

    // 8. Tentativa de encerramento com código errado falha e mantém a sala ativa
    speaker_ws
        .send(Message::Text(
            json!({ "type": "close_room", "confirm_code": "ERRADO" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    let mut got_error = false;
    for _ in 0..5 {
        let msg = recv_json(&mut speaker_ws).await;
        if msg["type"] == "error" {
            got_error = true;
            break;
        }
    }
    assert!(got_error);

    let still_alive = http.get(format!("http://{addr}/api/rooms/RUST26")).send().await.unwrap();
    assert_eq!(still_alive.status(), 200);

    // 9. Encerramento confirmado apaga tudo da memória e notifica todos os clientes
    speaker_ws
        .send(Message::Text(
            json!({ "type": "close_room", "confirm_code": "RUST26" })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

    for ws in [&mut speaker_ws, &mut screen_ws, &mut spec_ana, &mut spec_bob] {
        loop {
            let msg = recv_json(ws).await;
            if msg["type"] == "room_closed" {
                break;
            }
        }
    }

    let after_close = http.get(format!("http://{addr}/api/rooms/RUST26")).send().await.unwrap();
    assert_eq!(after_close.status(), 404);
}
