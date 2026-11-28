use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, RwLock},
};

use chrono::{DateTime, Utc};
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::protocol::{
    ConnectionCounts, MoveDirection, QuestionStatus, ScreenQuestionView, ScreenStateView,
    SpeakerQuestionView, SpeakerStateView, SpectatorQuestionView, SpectatorStateView,
};

const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const MAX_AUTHOR_LEN: usize = 60;
const MAX_QUESTION_LEN: usize = 600;
const MAX_TITLE_LEN: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomSignal {
    StateUpdated,
    RoomClosed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientRole {
    Spectator,
    Screen,
    Speaker,
}

#[derive(Debug, Clone)]
pub struct Question {
    pub id: Uuid,
    pub client_token: Option<String>,
    pub author_name: String,
    pub text: String,
    pub show_name: bool,
    pub status: QuestionStatus,
    pub created_at: DateTime<Utc>,
    pub answered_at: Option<DateTime<Utc>>,
}

#[derive(Debug)]
struct RoomInner {
    title: String,
    created_at: DateTime<Utc>,
    questions: HashMap<Uuid, Question>,
    pending_order: Vec<Uuid>,
    active_question_id: Option<Uuid>,
    active_at: Option<DateTime<Utc>>,
    completed_order: Vec<Uuid>,
    spectators_connected: usize,
    screens_connected: usize,
    speakers_connected: usize,
    closed: bool,
}

#[derive(Debug)]
pub struct Room {
    pub code: String,
    pub speaker_key: String,
    inner: RwLock<RoomInner>,
    tx: broadcast::Sender<RoomSignal>,
}

#[derive(Debug, Default)]
pub struct AppState {
    rooms: RwLock<HashMap<String, Arc<Room>>>,
}

impl AppState {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn create_room(
        &self,
        title: Option<String>,
        requested_code: Option<String>,
        requested_key: Option<String>,
    ) -> Result<Arc<Room>, String> {
        let clean_title = sanitize_title(title);
        let speaker_key = match requested_key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty()) {
            Some(k) => {
                if k.chars().count() < 4 || k.chars().count() > 32 {
                    return Err("A chave do palestrante deve ter entre 4 e 32 caracteres.".into());
                }
                k
            }
            None => random_code(8),
        };

        let mut rooms = self.rooms.write().expect("rooms lock poisoned");

        let code = match requested_code
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
        {
            Some(raw) => {
                let normalized = normalize_room_code(&raw)?;
                if rooms.contains_key(&normalized) {
                    return Err(format!("Já existe uma sala ativa com o código {normalized}."));
                }
                normalized
            }
            None => {
                let mut candidate = random_code(6);
                while rooms.contains_key(&candidate) {
                    candidate = random_code(6);
                }
                candidate
            }
        };

        let (tx, _) = broadcast::channel(256);
        let room = Arc::new(Room {
            code: code.clone(),
            speaker_key,
            inner: RwLock::new(RoomInner {
                title: clean_title,
                created_at: Utc::now(),
                questions: HashMap::new(),
                pending_order: Vec::new(),
                active_question_id: None,
                active_at: None,
                completed_order: Vec::new(),
                spectators_connected: 0,
                screens_connected: 0,
                speakers_connected: 0,
                closed: false,
            }),
            tx,
        });

        rooms.insert(code, room.clone());
        Ok(room)
    }

    pub fn get_room(&self, raw_code: &str) -> Option<Arc<Room>> {
        let normalized = raw_code.trim().to_ascii_uppercase();
        let rooms = self.rooms.read().expect("rooms lock poisoned");
        rooms.get(&normalized).cloned()
    }

    pub fn close_room(&self, raw_code: &str, confirm_code: &str) -> Result<(), String> {
        let normalized = raw_code.trim().to_ascii_uppercase();
        if confirm_code.trim().to_ascii_uppercase() != normalized {
            return Err("Código de confirmação não corresponde ao código da sala.".into());
        }

        let room = {
            let mut rooms = self.rooms.write().expect("rooms lock poisoned");
            rooms.remove(&normalized)
        };

        let Some(room) = room else {
            return Err("Sala não encontrada ou já encerrada.".into());
        };

        room.wipe_and_notify();
        Ok(())
    }

    #[cfg(test)]
    pub fn room_count(&self) -> usize {
        self.rooms.read().expect("rooms lock poisoned").len()
    }
}

impl Room {
    pub fn subscribe(&self) -> broadcast::Receiver<RoomSignal> {
        self.tx.subscribe()
    }

    pub fn verify_speaker_key(&self, key: &str) -> bool {
        self.speaker_key == key.trim()
    }

    pub fn is_closed(&self) -> bool {
        self.inner.read().expect("room lock poisoned").closed
    }

    pub fn title(&self) -> String {
        self.inner.read().expect("room lock poisoned").title.clone()
    }

    pub fn register_connection(&self, role: ClientRole) {
        {
            let mut inner = self.inner.write().expect("room lock poisoned");
            if inner.closed {
                return;
            }
            match role {
                ClientRole::Spectator => inner.spectators_connected += 1,
                ClientRole::Screen => inner.screens_connected += 1,
                ClientRole::Speaker => inner.speakers_connected += 1,
            }
        }
        let _ = self.tx.send(RoomSignal::StateUpdated);
    }

    pub fn unregister_connection(&self, role: ClientRole) {
        let should_notify = {
            let mut inner = self.inner.write().expect("room lock poisoned");
            match role {
                ClientRole::Spectator => {
                    inner.spectators_connected = inner.spectators_connected.saturating_sub(1);
                }
                ClientRole::Screen => {
                    inner.screens_connected = inner.screens_connected.saturating_sub(1);
                }
                ClientRole::Speaker => {
                    inner.speakers_connected = inner.speakers_connected.saturating_sub(1);
                }
            }
            !inner.closed
        };
        if should_notify {
            let _ = self.tx.send(RoomSignal::StateUpdated);
        }
    }

    pub fn submit_question(
        &self,
        author_name: String,
        text: String,
        show_name: bool,
        client_token: Option<String>,
    ) -> Result<Uuid, String> {
        let author = author_name.trim().to_string();
        if author.is_empty() {
            return Err("Informe seu nome antes de enviar a pergunta.".into());
        }
        if author.chars().count() > MAX_AUTHOR_LEN {
            return Err(format!(
                "O nome deve ter no máximo {MAX_AUTHOR_LEN} caracteres."
            ));
        }

        let body = text.trim().to_string();
        if body.is_empty() {
            return Err("Digite sua pergunta antes de enviar.".into());
        }
        if body.chars().count() > MAX_QUESTION_LEN {
            return Err(format!(
                "A pergunta deve ter no máximo {MAX_QUESTION_LEN} caracteres."
            ));
        }

        let id = Uuid::new_v4();
        let question = Question {
            id,
            client_token,
            author_name: author,
            text: body,
            show_name,
            status: QuestionStatus::Pending,
            created_at: Utc::now(),
            answered_at: None,
        };

        {
            let mut inner = self.inner.write().expect("room lock poisoned");
            if inner.closed {
                return Err("Esta palestra já foi encerrada.".into());
            }
            inner.questions.insert(id, question);
            inner.pending_order.push(id);
        }

        let _ = self.tx.send(RoomSignal::StateUpdated);
        Ok(id)
    }

    pub fn activate_question(&self, question_id: Uuid) -> Result<(), String> {
        {
            let mut inner = self.inner.write().expect("room lock poisoned");
            if inner.closed {
                return Err("Esta palestra já foi encerrada.".into());
            }
            if !inner.questions.contains_key(&question_id) {
                return Err("Pergunta não encontrada.".into());
            }
            activate_inner(&mut inner, question_id);
        }
        let _ = self.tx.send(RoomSignal::StateUpdated);
        Ok(())
    }

    pub fn activate_next(&self) -> Result<(), String> {
        {
            let mut inner = self.inner.write().expect("room lock poisoned");
            if inner.closed {
                return Err("Esta palestra já foi encerrada.".into());
            }
            let Some(next_id) = inner.pending_order.first().copied() else {
                return Err("Não há perguntas pendentes na fila.".into());
            };
            activate_inner(&mut inner, next_id);
        }
        let _ = self.tx.send(RoomSignal::StateUpdated);
        Ok(())
    }

    pub fn finish_active_question(&self) -> Result<(), String> {
        {
            let mut inner = self.inner.write().expect("room lock poisoned");
            if inner.closed {
                return Err("Esta palestra já foi encerrada.".into());
            }
            if !finish_inner(&mut inner) {
                return Err("Nenhuma pergunta está ativa no momento.".into());
            }
        }
        let _ = self.tx.send(RoomSignal::StateUpdated);
        Ok(())
    }

    pub fn finish_and_next(&self) -> Result<(), String> {
        {
            let mut inner = self.inner.write().expect("room lock poisoned");
            if inner.closed {
                return Err("Esta palestra já foi encerrada.".into());
            }
            finish_inner(&mut inner);
            if let Some(next_id) = inner.pending_order.first().copied() {
                activate_inner(&mut inner, next_id);
            }
        }
        let _ = self.tx.send(RoomSignal::StateUpdated);
        Ok(())
    }

    pub fn return_active_to_queue(&self) -> Result<(), String> {
        {
            let mut inner = self.inner.write().expect("room lock poisoned");
            if inner.closed {
                return Err("Esta palestra já foi encerrada.".into());
            }
            let Some(active_id) = inner.active_question_id.take() else {
                return Err("Nenhuma pergunta está ativa no momento.".into());
            };
            inner.active_at = None;
            if let Some(q) = inner.questions.get_mut(&active_id) {
                q.status = QuestionStatus::Pending;
            }
            inner.pending_order.insert(0, active_id);
        }
        let _ = self.tx.send(RoomSignal::StateUpdated);
        Ok(())
    }

    pub fn move_question(&self, question_id: Uuid, direction: MoveDirection) -> Result<(), String> {
        {
            let mut inner = self.inner.write().expect("room lock poisoned");
            if inner.closed {
                return Err("Esta palestra já foi encerrada.".into());
            }
            let Some(idx) = inner.pending_order.iter().position(|id| *id == question_id) else {
                return Err("A pergunta não está na fila pendente.".into());
            };
            let len = inner.pending_order.len();
            match direction {
                MoveDirection::Up => {
                    if idx > 0 {
                        inner.pending_order.swap(idx, idx - 1);
                    }
                }
                MoveDirection::Down => {
                    if idx + 1 < len {
                        inner.pending_order.swap(idx, idx + 1);
                    }
                }
                MoveDirection::Top => {
                    if idx > 0 {
                        let id = inner.pending_order.remove(idx);
                        inner.pending_order.insert(0, id);
                    }
                }
                MoveDirection::Bottom => {
                    if idx + 1 < len {
                        let id = inner.pending_order.remove(idx);
                        inner.pending_order.push(id);
                    }
                }
            }
        }
        let _ = self.tx.send(RoomSignal::StateUpdated);
        Ok(())
    }

    pub fn reorder_queue(&self, ordered_ids: Vec<Uuid>) -> Result<(), String> {
        {
            let mut inner = self.inner.write().expect("room lock poisoned");
            if inner.closed {
                return Err("Esta palestra já foi encerrada.".into());
            }
            let current_pending: HashSet<Uuid> = inner.pending_order.iter().copied().collect();
            let mut seen = HashSet::new();
            let mut new_order = Vec::with_capacity(inner.pending_order.len());

            for id in ordered_ids {
                if current_pending.contains(&id) && seen.insert(id) {
                    new_order.push(id);
                }
            }
            // Preserve any newly arrived pending questions not yet known to the client.
            for id in &inner.pending_order {
                if seen.insert(*id) {
                    new_order.push(*id);
                }
            }
            inner.pending_order = new_order;
        }
        let _ = self.tx.send(RoomSignal::StateUpdated);
        Ok(())
    }

    pub fn speaker_view(&self) -> SpeakerStateView {
        let inner = self.inner.read().expect("room lock poisoned");
        let active_question = inner
            .active_question_id
            .and_then(|id| inner.questions.get(&id))
            .map(to_speaker_question);

        let pending_questions = inner
            .pending_order
            .iter()
            .filter_map(|id| inner.questions.get(id))
            .map(to_speaker_question)
            .collect();

        let completed_questions = inner
            .completed_order
            .iter()
            .filter_map(|id| inner.questions.get(id))
            .map(to_speaker_question)
            .collect();

        SpeakerStateView {
            code: self.code.clone(),
            title: inner.title.clone(),
            created_at: inner.created_at,
            active_question,
            pending_questions,
            completed_questions,
            connections: ConnectionCounts {
                spectators: inner.spectators_connected,
                screens: inner.screens_connected,
                speakers: inner.speakers_connected,
            },
        }
    }

    pub fn screen_view(&self) -> ScreenStateView {
        let inner = self.inner.read().expect("room lock poisoned");
        let active_question = inner
            .active_question_id
            .and_then(|id| inner.questions.get(&id))
            .map(|q| ScreenQuestionView {
                id: q.id,
                text: q.text.clone(),
                author_name: if q.show_name {
                    Some(q.author_name.clone())
                } else {
                    None
                },
                show_name: q.show_name,
                activated_at: inner.active_at.unwrap_or(q.created_at),
            });

        ScreenStateView {
            code: self.code.clone(),
            title: inner.title.clone(),
            active_question,
        }
    }

    pub fn spectator_view(&self, client_token: Option<&str>) -> SpectatorStateView {
        let inner = self.inner.read().expect("room lock poisoned");
        let mut my_questions = Vec::new();

        if let Some(token) = client_token {
            let queue_positions: HashMap<Uuid, usize> = inner
                .pending_order
                .iter()
                .enumerate()
                .map(|(idx, id)| (*id, idx + 1))
                .collect();

            let mut owned: Vec<&Question> = inner
                .questions
                .values()
                .filter(|q| q.client_token.as_deref() == Some(token))
                .collect();
            owned.sort_by_key(|q| q.created_at);
            owned.reverse();

            for q in owned {
                my_questions.push(SpectatorQuestionView {
                    id: q.id,
                    author_name: q.author_name.clone(),
                    text: q.text.clone(),
                    show_name: q.show_name,
                    status: q.status,
                    queue_position: queue_positions.get(&q.id).copied(),
                    created_at: q.created_at,
                });
            }
        }

        SpectatorStateView {
            code: self.code.clone(),
            title: inner.title.clone(),
            has_active_question: inner.active_question_id.is_some(),
            pending_count: inner.pending_order.len(),
            my_questions,
        }
    }

    fn wipe_and_notify(&self) {
        {
            let mut inner = self.inner.write().expect("room lock poisoned");
            inner.closed = true;
            inner.title.clear();
            inner.questions.clear();
            inner.pending_order.clear();
            inner.completed_order.clear();
            inner.active_question_id = None;
            inner.active_at = None;
        }
        let _ = self.tx.send(RoomSignal::RoomClosed);
    }
}

fn activate_inner(inner: &mut RoomInner, question_id: Uuid) {
    if let Some(prev_id) = inner.active_question_id.take() {
        if prev_id != question_id {
            if let Some(prev_q) = inner.questions.get_mut(&prev_id) {
                prev_q.status = QuestionStatus::Pending;
            }
            if !inner.pending_order.contains(&prev_id) {
                inner.pending_order.insert(0, prev_id);
            }
        }
    }

    inner.pending_order.retain(|id| *id != question_id);
    inner.completed_order.retain(|id| *id != question_id);

    if let Some(q) = inner.questions.get_mut(&question_id) {
        q.status = QuestionStatus::Active;
        q.answered_at = None;
    }
    inner.active_question_id = Some(question_id);
    inner.active_at = Some(Utc::now());
}

fn finish_inner(inner: &mut RoomInner) -> bool {
    let Some(active_id) = inner.active_question_id.take() else {
        return false;
    };
    inner.active_at = None;
    if let Some(q) = inner.questions.get_mut(&active_id) {
        q.status = QuestionStatus::Completed;
        q.answered_at = Some(Utc::now());
    }
    inner.completed_order.retain(|id| *id != active_id);
    inner.completed_order.insert(0, active_id);
    true
}

fn to_speaker_question(q: &Question) -> SpeakerQuestionView {
    SpeakerQuestionView {
        id: q.id,
        author_name: q.author_name.clone(),
        text: q.text.clone(),
        show_name: q.show_name,
        status: q.status,
        created_at: q.created_at,
        answered_at: q.answered_at,
    }
}

fn sanitize_title(title: Option<String>) -> String {
    let trimmed = title.unwrap_or_default().trim().to_string();
    if trimmed.is_empty() {
        return "Palestra ao Vivo".to_string();
    }
    trimmed.chars().take(MAX_TITLE_LEN).collect()
}

pub fn normalize_room_code(raw: &str) -> Result<String, String> {
    let code = raw.trim().to_ascii_uppercase();
    let len = code.len();
    if !(3..=20).contains(&len) {
        return Err("O código da palestra deve ter entre 3 e 20 caracteres.".into());
    }
    if !code
        .bytes()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err("Use apenas letras, números, '-' ou '_' no código da palestra.".into());
    }
    Ok(code)
}

fn random_code(len: usize) -> String {
    let mut out = String::with_capacity(len);
    while out.len() < len {
        let uuid = Uuid::new_v4();
        for byte in uuid.as_bytes() {
            if out.len() == len {
                break;
            }
            let idx = (*byte as usize) % CODE_ALPHABET.len();
            out.push(CODE_ALPHABET[idx] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_lifecycle_ordering_and_privacy() {
        let state = AppState::new();
        let room = state
            .create_room(
                Some("Arquitetura Rust".into()),
                Some("rust26".into()),
                Some("secret".into()),
            )
            .unwrap();
        assert_eq!(room.code, "RUST26");
        assert_eq!(state.room_count(), 1);

        // Duplicate code rejected
        assert!(state.create_room(None, Some("RUST26".into()), None).is_err());

        // Validation errors
        assert!(room.submit_question("   ".into(), "Oi".into(), true, None).is_err());
        assert!(room.submit_question("Maria".into(), "   ".into(), true, None).is_err());

        let q1 = room
            .submit_question("Maria".into(), "Primeira?".into(), true, Some("t1".into()))
            .unwrap();
        let q2 = room
            .submit_question("João".into(), "Segunda?".into(), false, Some("t2".into()))
            .unwrap();
        let q3 = room
            .submit_question("Carla".into(), "Terceira?".into(), true, Some("t3".into()))
            .unwrap();

        // Move q3 to top
        room.move_question(q3, MoveDirection::Top).unwrap();
        let view = room.speaker_view();
        let pending_ids: Vec<Uuid> = view.pending_questions.iter().map(|q| q.id).collect();
        assert_eq!(pending_ids, vec![q3, q1, q2]);

        // Reorder with partial list preserves unseen pending item (q2)
        room.reorder_queue(vec![q1, q3]).unwrap();
        let view = room.speaker_view();
        let pending_ids: Vec<Uuid> = view.pending_questions.iter().map(|q| q.id).collect();
        assert_eq!(pending_ids, vec![q1, q3, q2]);

        // Activate anonymous question q2 and check ScreenStateView privacy
        room.activate_question(q2).unwrap();
        let screen = room.screen_view();
        let active = screen.active_question.expect("active question on screen");
        assert_eq!(active.id, q2);
        assert_eq!(active.author_name, None);
        assert!(!active.show_name);

        // Finish active question -> screen returns to standby
        room.finish_active_question().unwrap();
        assert!(room.screen_view().active_question.is_none());
        let speaker = room.speaker_view();
        assert_eq!(speaker.completed_questions.len(), 1);
        assert_eq!(speaker.completed_questions[0].id, q2);

        // Close requires exact confirmation code
        assert!(state.close_room("RUST26", "WRONG").is_err());
        assert_eq!(state.room_count(), 1);

        state.close_room("RUST26", "rust26").unwrap();
        assert_eq!(state.room_count(), 0);
        assert!(room.is_closed());
        assert!(room.speaker_view().pending_questions.is_empty());
        assert!(room.speaker_view().completed_questions.is_empty());
    }
}
