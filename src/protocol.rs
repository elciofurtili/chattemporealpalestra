use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionStatus {
    Pending,
    Active,
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveDirection {
    Up,
    Down,
    Top,
    Bottom,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateRoomRequest {
    pub title: Option<String>,
    pub code: Option<String>,
    pub speaker_key: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateRoomResponse {
    pub code: String,
    pub title: String,
    pub speaker_key: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RoomInfoResponse {
    pub code: String,
    pub title: String,
    pub active: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VerifySpeakerRequest {
    pub speaker_key: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct VerifySpeakerResponse {
    pub valid: bool,
    pub code: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpeakerQuestionView {
    pub id: Uuid,
    pub author_name: String,
    pub text: String,
    pub show_name: bool,
    pub status: QuestionStatus,
    pub created_at: DateTime<Utc>,
    pub answered_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScreenQuestionView {
    pub id: Uuid,
    pub text: String,
    pub author_name: Option<String>,
    pub show_name: bool,
    pub activated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpectatorQuestionView {
    pub id: Uuid,
    pub author_name: String,
    pub text: String,
    pub show_name: bool,
    pub status: QuestionStatus,
    pub queue_position: Option<usize>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConnectionCounts {
    pub spectators: usize,
    pub screens: usize,
    pub speakers: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpeakerStateView {
    pub code: String,
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub active_question: Option<SpeakerQuestionView>,
    pub pending_questions: Vec<SpeakerQuestionView>,
    pub completed_questions: Vec<SpeakerQuestionView>,
    pub connections: ConnectionCounts,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScreenStateView {
    pub code: String,
    pub title: String,
    pub active_question: Option<ScreenQuestionView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpectatorStateView {
    pub code: String,
    pub title: String,
    pub has_active_question: bool,
    pub pending_count: usize,
    pub my_questions: Vec<SpectatorQuestionView>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SpectatorCommand {
    SubmitQuestion {
        author_name: String,
        text: String,
        show_name: bool,
    },
    Ping,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SpeakerCommand {
    ActivateQuestion {
        question_id: Uuid,
    },
    ActivateNext,
    FinishQuestion,
    FinishAndNext,
    ReturnToQueue,
    MoveQuestion {
        question_id: Uuid,
        direction: MoveDirection,
    },
    ReorderQueue {
        ordered_ids: Vec<Uuid>,
    },
    CloseRoom {
        confirm_code: String,
    },
    Ping,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage<T> {
    State { data: T },
    QuestionAccepted { question_id: Uuid },
    Error { message: String },
    RoomClosed { message: String },
    Pong,
}
