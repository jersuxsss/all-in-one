use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Poll {
    pub id: String,
    pub channel_id: String,
    #[serde(default)]
    pub server_id: Option<String>,
    pub author_id: String,
    pub author_name: String,
    pub question: String,
    pub options: Vec<String>,
    #[serde(default)]
    pub votes: HashMap<String, usize>,
    #[serde(default)]
    pub voter_names: HashMap<String, String>,
    #[serde(default)]
    pub closed: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Reminder {
    pub id: String,
    pub user_id: String,
    pub username: String,
    pub channel_id: String,
    #[serde(default)]
    pub server_id: Option<String>,
    pub text: String,
    pub due_at: i64,
    pub created_at: i64,
    /// pending | fired | cancelled | done
    #[serde(default = "default_pending")]
    pub status: String,
    #[serde(default)]
    pub attempts: u32,
}

fn default_pending() -> String {
    "pending".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TodoItem {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub done: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TriviaSession {
    pub user_id: String,
    pub question_idx: usize,
    #[serde(default)]
    pub score: u32,
    #[serde(default)]
    pub streak: u32,
    #[serde(default)]
    pub best_streak: u32,
    #[serde(default)]
    pub asked: u32,
    #[serde(default)]
    pub answered: bool,
    #[serde(default)]
    pub finished: bool,
    #[serde(default)]
    pub recorded: bool,
    #[serde(default)]
    pub topic: String,
    pub started_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TriviaScore {
    pub user_id: String,
    pub username: String,
    pub best_score: i64,
    pub best_streak: i64,
    pub games_played: i64,
    pub total_correct: i64,
    pub total_asked: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RpsStats {
    pub user_id: String,
    pub username: String,
    pub wins: i64,
    pub losses: i64,
    pub ties: i64,
    pub updated_at: i64,
}

impl RpsStats {
    pub fn played(&self) -> i64 {
        self.wins + self.losses + self.ties
    }

    pub fn win_rate(&self) -> i64 {
        let played = self.played();
        if played == 0 {
            0
        } else {
            (self.wins * 100) / played
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GameStats {
    pub user_id: String,
    pub game: String,
    pub username: String,
    pub wins: i64,
    pub losses: i64,
    pub ties: i64,
    pub updated_at: i64,
}

impl GameStats {
    pub fn played(&self) -> i64 {
        self.wins + self.losses + self.ties
    }

    pub fn win_rate(&self) -> i64 {
        let played = self.played();
        if played == 0 {
            0
        } else {
            (self.wins * 100) / played
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HangmanSession {
    pub user_id: String,
    pub word: String,
    pub hint: String,
    pub guessed: String,
    pub wrong: u32,
    pub finished: bool,
    pub won: bool,
    pub started_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TicTacToeSession {
    pub user_id: String,
    pub board: String,
    pub finished: bool,
    pub started_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BlackjackSession {
    pub user_id: String,
    pub deck: String,
    pub player: String,
    pub dealer: String,
    pub finished: bool,
    pub started_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GuessSession {
    pub user_id: String,
    pub target: i64,
    pub attempts: u32,
    pub finished: bool,
    pub started_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Note {
    pub id: String,
    pub user_id: String,
    pub title: String,
    pub body: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Stats {
    #[serde(default)]
    pub commands_run: u64,
    #[serde(default)]
    pub interactions: u64,
    #[serde(default)]
    pub messages_sent: u64,
    #[serde(default)]
    pub polls_created: u64,
    #[serde(default)]
    pub reminders_set: u64,
    #[serde(default)]
    pub trivia_answered: u64,
}

/// Legacy JSON store shape, kept only to migrate old `data/store.json` files into SQLite.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Store {
    #[serde(default)]
    pub polls: HashMap<String, Poll>,
    #[serde(default)]
    pub reminders: Vec<Reminder>,
    #[serde(default)]
    pub todos: HashMap<String, Vec<TodoItem>>,
    #[serde(default)]
    pub trivia: HashMap<String, TriviaSession>,
    #[serde(default)]
    pub stats: Stats,
}
