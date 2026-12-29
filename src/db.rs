use crate::store::{
    BlackjackSession, GameStats, GuessSession, HangmanSession, Note, Poll, Reminder, RpsStats,
    Store, TicTacToeSession, TodoItem, TriviaScore, TriviaSession,
};
use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS polls (
    id TEXT PRIMARY KEY,
    channel_id TEXT NOT NULL,
    server_id TEXT,
    author_id TEXT NOT NULL,
    author_name TEXT NOT NULL,
    question TEXT NOT NULL,
    options TEXT NOT NULL,
    votes TEXT NOT NULL,
    voter_names TEXT NOT NULL,
    closed INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS reminders (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    username TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    server_id TEXT,
    text TEXT NOT NULL,
    due_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    attempts INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_reminders_status_due ON reminders(status, due_at);
CREATE INDEX IF NOT EXISTS idx_reminders_user ON reminders(user_id, status);

CREATE TABLE IF NOT EXISTS todos (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    text TEXT NOT NULL,
    done INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_todos_user ON todos(user_id, created_at);

CREATE TABLE IF NOT EXISTS notes (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_notes_user ON notes(user_id, updated_at);

CREATE TABLE IF NOT EXISTS trivia_sessions (
    user_id TEXT PRIMARY KEY,
    question_idx INTEGER NOT NULL,
    score INTEGER NOT NULL DEFAULT 0,
    streak INTEGER NOT NULL DEFAULT 0,
    best_streak INTEGER NOT NULL DEFAULT 0,
    asked INTEGER NOT NULL DEFAULT 0,
    answered INTEGER NOT NULL DEFAULT 0,
    finished INTEGER NOT NULL DEFAULT 0,
    recorded INTEGER NOT NULL DEFAULT 0,
    topic TEXT NOT NULL DEFAULT 'random',
    started_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS trivia_scores (
    user_id TEXT PRIMARY KEY,
    username TEXT NOT NULL,
    best_score INTEGER NOT NULL DEFAULT 0,
    best_streak INTEGER NOT NULL DEFAULT 0,
    games_played INTEGER NOT NULL DEFAULT 0,
    total_correct INTEGER NOT NULL DEFAULT 0,
    total_asked INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS rps_stats (
    user_id TEXT PRIMARY KEY,
    username TEXT NOT NULL,
    wins INTEGER NOT NULL DEFAULT 0,
    losses INTEGER NOT NULL DEFAULT 0,
    ties INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS bot_stats (
    key TEXT PRIMARY KEY,
    value INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS command_usage (
    command TEXT PRIMARY KEY,
    count INTEGER NOT NULL DEFAULT 0,
    last_used_at INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS game_stats (
    user_id TEXT NOT NULL,
    game TEXT NOT NULL,
    username TEXT NOT NULL,
    wins INTEGER NOT NULL DEFAULT 0,
    losses INTEGER NOT NULL DEFAULT 0,
    ties INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (user_id, game)
);

CREATE TABLE IF NOT EXISTS hangman_sessions (
    user_id TEXT PRIMARY KEY,
    word TEXT NOT NULL,
    hint TEXT NOT NULL,
    guessed TEXT NOT NULL,
    wrong INTEGER NOT NULL DEFAULT 0,
    finished INTEGER NOT NULL DEFAULT 0,
    won INTEGER NOT NULL DEFAULT 0,
    started_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS tictactoe_sessions (
    user_id TEXT PRIMARY KEY,
    board TEXT NOT NULL,
    finished INTEGER NOT NULL DEFAULT 0,
    started_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS blackjack_sessions (
    user_id TEXT PRIMARY KEY,
    deck TEXT NOT NULL,
    player TEXT NOT NULL,
    dealer TEXT NOT NULL,
    finished INTEGER NOT NULL DEFAULT 0,
    started_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS guess_sessions (
    user_id TEXT PRIMARY KEY,
    target INTEGER NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    finished INTEGER NOT NULL DEFAULT 0,
    started_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS wyr_votes (
    question_id INTEGER NOT NULL,
    option INTEGER NOT NULL,
    votes INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (question_id, option)
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    detail TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
"#;

#[derive(Debug, Clone, Serialize)]
pub struct AuditEntry {
    pub id: i64,
    pub actor: String,
    pub action: String,
    pub detail: String,
    pub created_at: i64,
}

#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    pub async fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        let conn = Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;",
        )
        .context("configuring SQLite")?;
        conn.execute_batch(SCHEMA)
            .context("creating SQLite schema")?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub async fn is_empty(&self) -> Result<bool> {
        let conn = self.conn.lock().await;
        for table in [
            "polls",
            "reminders",
            "todos",
            "notes",
            "trivia_sessions",
            "trivia_scores",
            "rps_stats",
            "bot_stats",
            "command_usage",
        ] {
            let count: i64 =
                conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get(0)
                })?;
            if count > 0 {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub async fn import_legacy(&self, store: &Store) -> Result<()> {
        for poll in store.polls.values() {
            self.insert_poll(poll).await?;
        }
        for reminder in &store.reminders {
            self.insert_reminder(reminder).await?;
        }
        for (user_id, items) in &store.todos {
            for item in items {
                self.add_todo(user_id, item).await?;
            }
        }
        for session in store.trivia.values() {
            self.save_trivia_session(session).await?;
        }
        for (key, value) in [
            ("commands_run", store.stats.commands_run),
            ("interactions", store.stats.interactions),
            ("messages_sent", store.stats.messages_sent),
            ("polls_created", store.stats.polls_created),
            ("reminders_set", store.stats.reminders_set),
            ("trivia_answered", store.stats.trivia_answered),
        ] {
            if value > 0 {
                self.bump_stat(key, value as i64).await?;
            }
        }
        Ok(())
    }

    // ---------- polls ----------

    pub async fn insert_poll(&self, poll: &Poll) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT OR REPLACE INTO polls (id, channel_id, server_id, author_id, author_name, question, options, votes, voter_names, closed, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                poll.id,
                poll.channel_id,
                poll.server_id,
                poll.author_id,
                poll.author_name,
                poll.question,
                serde_json::to_string(&poll.options)?,
                serde_json::to_string(&poll.votes)?,
                serde_json::to_string(&poll.voter_names)?,
                poll.closed as i64,
                poll.created_at,
            ],
        )?;
        Ok(())
    }

    pub async fn get_poll(&self, id: &str) -> Result<Option<Poll>> {
        let conn = self.conn.lock().await;
        let poll = conn
            .query_row(
                "SELECT id, channel_id, server_id, author_id, author_name, question, options, votes, voter_names, closed, created_at
                 FROM polls WHERE id = ?1",
                params![id],
                |row| {
                    Ok(Poll {
                        id: row.get(0)?,
                        channel_id: row.get(1)?,
                        server_id: row.get(2)?,
                        author_id: row.get(3)?,
                        author_name: row.get(4)?,
                        question: row.get(5)?,
                        options: serde_json::from_str(&row.get::<_, String>(6)?).unwrap_or_default(),
                        votes: serde_json::from_str(&row.get::<_, String>(7)?).unwrap_or_default(),
                        voter_names: serde_json::from_str(&row.get::<_, String>(8)?).unwrap_or_default(),
                        closed: row.get::<_, i64>(9)? != 0,
                        created_at: row.get(10)?,
                    })
                },
            )
            .optional()?;
        Ok(poll)
    }

    pub async fn update_poll(&self, poll: &Poll) -> Result<()> {
        self.insert_poll(poll).await
    }

    // ---------- reminders ----------

    pub async fn insert_reminder(&self, reminder: &Reminder) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT OR REPLACE INTO reminders (id, user_id, username, channel_id, server_id, text, due_at, created_at, status, attempts)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                reminder.id,
                reminder.user_id,
                reminder.username,
                reminder.channel_id,
                reminder.server_id,
                reminder.text,
                reminder.due_at,
                reminder.created_at,
                reminder.status,
                reminder.attempts as i64,
            ],
        )?;
        Ok(())
    }

    pub async fn update_reminder(&self, reminder: &Reminder) -> Result<()> {
        self.insert_reminder(reminder).await
    }

    pub async fn get_reminder(&self, id: &str) -> Result<Option<Reminder>> {
        let conn = self.conn.lock().await;
        let reminder = conn
            .query_row(
                "SELECT id, user_id, username, channel_id, server_id, text, due_at, created_at, status, attempts
                 FROM reminders WHERE id = ?1",
                params![id],
                map_reminder,
            )
            .optional()?;
        Ok(reminder)
    }

    pub async fn due_reminders(&self, now: i64) -> Result<Vec<Reminder>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT id, user_id, username, channel_id, server_id, text, due_at, created_at, status, attempts
             FROM reminders WHERE status = 'pending' AND due_at <= ?1 ORDER BY due_at ASC",
        )?;
        let rows = stmt.query_map(params![now], map_reminder)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub async fn pending_reminders(&self, user_id: &str) -> Result<Vec<Reminder>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT id, user_id, username, channel_id, server_id, text, due_at, created_at, status, attempts
             FROM reminders WHERE user_id = ?1 AND status = 'pending' ORDER BY due_at ASC",
        )?;
        let rows = stmt.query_map(params![user_id], map_reminder)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub async fn prune_reminders(&self, cutoff: i64) -> Result<usize> {
        let conn = self.conn.lock().await;
        let removed = conn.execute(
            "DELETE FROM reminders WHERE status != 'pending' AND created_at <= ?1",
            params![cutoff],
        )?;
        Ok(removed)
    }

    // ---------- todos ----------

    pub async fn list_todos(&self, user_id: &str) -> Result<Vec<TodoItem>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT id, text, done, created_at FROM todos WHERE user_id = ?1 ORDER BY created_at ASC, rowid ASC",
        )?;
        let rows = stmt.query_map(params![user_id], |row| {
            Ok(TodoItem {
                id: row.get(0)?,
                text: row.get(1)?,
                done: row.get::<_, i64>(2)? != 0,
                created_at: row.get(3)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub async fn add_todo(&self, user_id: &str, item: &TodoItem) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT OR REPLACE INTO todos (id, user_id, text, done, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![item.id, user_id, item.text, item.done as i64, item.created_at],
        )?;
        Ok(())
    }

    pub async fn set_todo_done(&self, user_id: &str, id: &str, done: bool) -> Result<bool> {
        let conn = self.conn.lock().await;
        let changed = conn.execute(
            "UPDATE todos SET done = ?1 WHERE user_id = ?2 AND id = ?3",
            params![done as i64, user_id, id],
        )?;
        Ok(changed > 0)
    }

    pub async fn remove_todo(&self, user_id: &str, id: &str) -> Result<bool> {
        let conn = self.conn.lock().await;
        let changed = conn.execute(
            "DELETE FROM todos WHERE user_id = ?1 AND id = ?2",
            params![user_id, id],
        )?;
        Ok(changed > 0)
    }

    pub async fn clear_todos(&self, user_id: &str, all: bool) -> Result<usize> {
        let conn = self.conn.lock().await;
        let changed = if all {
            conn.execute("DELETE FROM todos WHERE user_id = ?1", params![user_id])?
        } else {
            conn.execute(
                "DELETE FROM todos WHERE user_id = ?1 AND done = 1",
                params![user_id],
            )?
        };
        Ok(changed)
    }

    // ---------- notes ----------

    pub async fn add_note(&self, note: &Note) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT OR REPLACE INTO notes (id, user_id, title, body, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                note.id,
                note.user_id,
                note.title,
                note.body,
                note.created_at,
                note.updated_at
            ],
        )?;
        Ok(())
    }

    pub async fn list_notes(&self, user_id: &str) -> Result<Vec<Note>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT id, user_id, title, body, created_at, updated_at FROM notes WHERE user_id = ?1 ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map(params![user_id], map_note)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub async fn get_note(&self, user_id: &str, id: &str) -> Result<Option<Note>> {
        let conn = self.conn.lock().await;
        let note = conn
            .query_row(
                "SELECT id, user_id, title, body, created_at, updated_at FROM notes WHERE user_id = ?1 AND id = ?2",
                params![user_id, id],
                map_note,
            )
            .optional()?;
        Ok(note)
    }

    pub async fn remove_note(&self, user_id: &str, id: &str) -> Result<bool> {
        let conn = self.conn.lock().await;
        let changed = conn.execute(
            "DELETE FROM notes WHERE user_id = ?1 AND id = ?2",
            params![user_id, id],
        )?;
        Ok(changed > 0)
    }

    pub async fn clear_notes(&self, user_id: &str) -> Result<usize> {
        let conn = self.conn.lock().await;
        let changed = conn.execute("DELETE FROM notes WHERE user_id = ?1", params![user_id])?;
        Ok(changed)
    }

    // ---------- trivia ----------

    pub async fn get_trivia_session(&self, user_id: &str) -> Result<Option<TriviaSession>> {
        let conn = self.conn.lock().await;
        let session = conn
            .query_row(
                "SELECT user_id, question_idx, score, streak, best_streak, asked, answered, finished, recorded, topic, started_at
                 FROM trivia_sessions WHERE user_id = ?1",
                params![user_id],
                |row| {
                    Ok(TriviaSession {
                        user_id: row.get(0)?,
                        question_idx: row.get::<_, i64>(1)? as usize,
                        score: row.get::<_, i64>(2)? as u32,
                        streak: row.get::<_, i64>(3)? as u32,
                        best_streak: row.get::<_, i64>(4)? as u32,
                        asked: row.get::<_, i64>(5)? as u32,
                        answered: row.get::<_, i64>(6)? != 0,
                        finished: row.get::<_, i64>(7)? != 0,
                        recorded: row.get::<_, i64>(8)? != 0,
                        topic: row.get(9)?,
                        started_at: row.get(10)?,
                    })
                },
            )
            .optional()?;
        Ok(session)
    }

    pub async fn save_trivia_session(&self, session: &TriviaSession) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT OR REPLACE INTO trivia_sessions (user_id, question_idx, score, streak, best_streak, asked, answered, finished, recorded, topic, started_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                session.user_id,
                session.question_idx as i64,
                session.score as i64,
                session.streak as i64,
                session.best_streak as i64,
                session.asked as i64,
                session.answered as i64,
                session.finished as i64,
                session.recorded as i64,
                session.topic,
                session.started_at,
            ],
        )?;
        Ok(())
    }

    pub async fn record_trivia_game(
        &self,
        user_id: &str,
        username: &str,
        score: u32,
        asked: u32,
        best_streak: u32,
        now: i64,
    ) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT INTO trivia_scores (user_id, username, best_score, best_streak, games_played, total_correct, total_asked, updated_at)
             VALUES (?1, ?2, ?3, ?4, 1, ?3, ?5, ?6)
             ON CONFLICT(user_id) DO UPDATE SET
                username = excluded.username,
                best_score = MAX(trivia_scores.best_score, excluded.best_score),
                best_streak = MAX(trivia_scores.best_streak, excluded.best_streak),
                games_played = trivia_scores.games_played + 1,
                total_correct = trivia_scores.total_correct + excluded.total_correct,
                total_asked = trivia_scores.total_asked + excluded.total_asked,
                updated_at = excluded.updated_at",
            params![user_id, username, score as i64, best_streak as i64, asked as i64, now],
        )?;
        Ok(())
    }

    pub async fn get_trivia_score(&self, user_id: &str) -> Result<Option<TriviaScore>> {
        let conn = self.conn.lock().await;
        let score = conn
            .query_row(
                "SELECT user_id, username, best_score, best_streak, games_played, total_correct, total_asked, updated_at
                 FROM trivia_scores WHERE user_id = ?1",
                params![user_id],
                |row| {
                    Ok(TriviaScore {
                        user_id: row.get(0)?,
                        username: row.get(1)?,
                        best_score: row.get(2)?,
                        best_streak: row.get(3)?,
                        games_played: row.get(4)?,
                        total_correct: row.get(5)?,
                        total_asked: row.get(6)?,
                        updated_at: row.get(7)?,
                    })
                },
            )
            .optional()?;
        Ok(score)
    }

    pub async fn top_trivia(&self, limit: i64) -> Result<Vec<TriviaScore>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT user_id, username, best_score, best_streak, games_played, total_correct, total_asked, updated_at
             FROM trivia_scores ORDER BY best_score DESC, best_streak DESC, total_correct DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            Ok(TriviaScore {
                user_id: row.get(0)?,
                username: row.get(1)?,
                best_score: row.get(2)?,
                best_streak: row.get(3)?,
                games_played: row.get(4)?,
                total_correct: row.get(5)?,
                total_asked: row.get(6)?,
                updated_at: row.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // ---------- rock paper scissors ----------

    pub async fn record_rps(
        &self,
        user_id: &str,
        username: &str,
        outcome: &str,
        now: i64,
    ) -> Result<RpsStats> {
        let (win, loss, tie) = match outcome {
            "win" => (1i64, 0i64, 0i64),
            "loss" => (0, 1, 0),
            _ => (0, 0, 1),
        };
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT INTO rps_stats (user_id, username, wins, losses, ties, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(user_id) DO UPDATE SET
                username = excluded.username,
                wins = rps_stats.wins + excluded.wins,
                losses = rps_stats.losses + excluded.losses,
                ties = rps_stats.ties + excluded.ties,
                updated_at = excluded.updated_at",
            params![user_id, username, win, loss, tie, now],
        )?;
        let stats = conn.query_row(
            "SELECT user_id, username, wins, losses, ties, updated_at FROM rps_stats WHERE user_id = ?1",
            params![user_id],
            map_rps,
        )?;
        Ok(stats)
    }

    pub async fn get_rps(&self, user_id: &str) -> Result<Option<RpsStats>> {
        let conn = self.conn.lock().await;
        let stats = conn
            .query_row(
                "SELECT user_id, username, wins, losses, ties, updated_at FROM rps_stats WHERE user_id = ?1",
                params![user_id],
                map_rps,
            )
            .optional()?;
        Ok(stats)
    }

    pub async fn top_rps(&self, limit: i64) -> Result<Vec<RpsStats>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT user_id, username, wins, losses, ties, updated_at FROM rps_stats
             ORDER BY wins DESC, (wins - losses) DESC, ties ASC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], map_rps)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // ---------- game stats & sessions ----------

    pub async fn record_game(
        &self,
        user_id: &str,
        username: &str,
        game: &str,
        outcome: &str,
        now: i64,
    ) -> Result<GameStats> {
        let (win, loss, tie) = match outcome {
            "win" => (1i64, 0i64, 0i64),
            "loss" => (0, 1, 0),
            _ => (0, 0, 1),
        };
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT INTO game_stats (user_id, game, username, wins, losses, ties, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(user_id, game) DO UPDATE SET
                username = excluded.username,
                wins = game_stats.wins + excluded.wins,
                losses = game_stats.losses + excluded.losses,
                ties = game_stats.ties + excluded.ties,
                updated_at = excluded.updated_at",
            params![user_id, game, username, win, loss, tie, now],
        )?;
        let stats = conn.query_row(
            "SELECT user_id, game, username, wins, losses, ties, updated_at
             FROM game_stats WHERE user_id = ?1 AND game = ?2",
            params![user_id, game],
            map_game_stats,
        )?;
        Ok(stats)
    }

    pub async fn get_game_stats(&self, user_id: &str, game: &str) -> Result<Option<GameStats>> {
        let conn = self.conn.lock().await;
        let stats = conn
            .query_row(
                "SELECT user_id, game, username, wins, losses, ties, updated_at
                 FROM game_stats WHERE user_id = ?1 AND game = ?2",
                params![user_id, game],
                map_game_stats,
            )
            .optional()?;
        Ok(stats)
    }

    pub async fn top_game(&self, game: &str, limit: i64) -> Result<Vec<GameStats>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT user_id, game, username, wins, losses, ties, updated_at
             FROM game_stats WHERE game = ?1
             ORDER BY wins DESC, (wins - losses) DESC, ties ASC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![game, limit], map_game_stats)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub async fn game_totals(&self) -> Result<(i64, i64, i64)> {
        let conn = self.conn.lock().await;
        let totals = conn.query_row(
            "SELECT COALESCE(SUM(wins), 0), COALESCE(SUM(losses), 0), COALESCE(SUM(ties), 0) FROM game_stats",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        Ok(totals)
    }

    pub async fn wyr_total(&self) -> Result<i64> {
        let conn = self.conn.lock().await;
        let total = conn.query_row("SELECT COALESCE(SUM(votes), 0) FROM wyr_votes", [], |row| {
            row.get(0)
        })?;
        Ok(total)
    }

    pub async fn get_hangman(&self, user_id: &str) -> Result<Option<HangmanSession>> {
        let conn = self.conn.lock().await;
        let session = conn
            .query_row(
                "SELECT user_id, word, hint, guessed, wrong, finished, won, started_at
                 FROM hangman_sessions WHERE user_id = ?1",
                params![user_id],
                |row| {
                    Ok(HangmanSession {
                        user_id: row.get(0)?,
                        word: row.get(1)?,
                        hint: row.get(2)?,
                        guessed: row.get(3)?,
                        wrong: row.get::<_, i64>(4)? as u32,
                        finished: row.get::<_, i64>(5)? != 0,
                        won: row.get::<_, i64>(6)? != 0,
                        started_at: row.get(7)?,
                    })
                },
            )
            .optional()?;
        Ok(session)
    }

    pub async fn save_hangman(&self, session: &HangmanSession) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT OR REPLACE INTO hangman_sessions (user_id, word, hint, guessed, wrong, finished, won, started_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                session.user_id,
                session.word,
                session.hint,
                session.guessed,
                session.wrong as i64,
                session.finished as i64,
                session.won as i64,
                session.started_at,
            ],
        )?;
        Ok(())
    }

    pub async fn get_ttt(&self, user_id: &str) -> Result<Option<TicTacToeSession>> {
        let conn = self.conn.lock().await;
        let session = conn
            .query_row(
                "SELECT user_id, board, finished, started_at FROM tictactoe_sessions WHERE user_id = ?1",
                params![user_id],
                |row| {
                    Ok(TicTacToeSession {
                        user_id: row.get(0)?,
                        board: row.get(1)?,
                        finished: row.get::<_, i64>(2)? != 0,
                        started_at: row.get(3)?,
                    })
                },
            )
            .optional()?;
        Ok(session)
    }

    pub async fn save_ttt(&self, session: &TicTacToeSession) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT OR REPLACE INTO tictactoe_sessions (user_id, board, finished, started_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                session.user_id,
                session.board,
                session.finished as i64,
                session.started_at,
            ],
        )?;
        Ok(())
    }

    pub async fn get_blackjack(&self, user_id: &str) -> Result<Option<BlackjackSession>> {
        let conn = self.conn.lock().await;
        let session = conn
            .query_row(
                "SELECT user_id, deck, player, dealer, finished, started_at FROM blackjack_sessions WHERE user_id = ?1",
                params![user_id],
                |row| {
                    Ok(BlackjackSession {
                        user_id: row.get(0)?,
                        deck: row.get(1)?,
                        player: row.get(2)?,
                        dealer: row.get(3)?,
                        finished: row.get::<_, i64>(4)? != 0,
                        started_at: row.get(5)?,
                    })
                },
            )
            .optional()?;
        Ok(session)
    }

    pub async fn save_blackjack(&self, session: &BlackjackSession) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT OR REPLACE INTO blackjack_sessions (user_id, deck, player, dealer, finished, started_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                session.user_id,
                session.deck,
                session.player,
                session.dealer,
                session.finished as i64,
                session.started_at,
            ],
        )?;
        Ok(())
    }

    pub async fn get_guess(&self, user_id: &str) -> Result<Option<GuessSession>> {
        let conn = self.conn.lock().await;
        let session = conn
            .query_row(
                "SELECT user_id, target, attempts, finished, started_at FROM guess_sessions WHERE user_id = ?1",
                params![user_id],
                |row| {
                    Ok(GuessSession {
                        user_id: row.get(0)?,
                        target: row.get(1)?,
                        attempts: row.get::<_, i64>(2)? as u32,
                        finished: row.get::<_, i64>(3)? != 0,
                        started_at: row.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(session)
    }

    pub async fn save_guess(&self, session: &GuessSession) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT OR REPLACE INTO guess_sessions (user_id, target, attempts, finished, started_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                session.user_id,
                session.target,
                session.attempts as i64,
                session.finished as i64,
                session.started_at,
            ],
        )?;
        Ok(())
    }

    pub async fn wyr_vote(&self, question_id: i64, option: i64) -> Result<(i64, i64)> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT INTO wyr_votes (question_id, option, votes) VALUES (?1, ?2, 1)
             ON CONFLICT(question_id, option) DO UPDATE SET votes = votes + 1",
            params![question_id, option],
        )?;
        let a: i64 = conn.query_row(
            "SELECT COALESCE(SUM(votes), 0) FROM wyr_votes WHERE question_id = ?1 AND option = 0",
            params![question_id],
            |row| row.get(0),
        )?;
        let b: i64 = conn.query_row(
            "SELECT COALESCE(SUM(votes), 0) FROM wyr_votes WHERE question_id = ?1 AND option = 1",
            params![question_id],
            |row| row.get(0),
        )?;
        Ok((a, b))
    }

    // ---------- stats ----------

    pub async fn bump_stat(&self, key: &str, delta: i64) -> Result<()> {
        if delta == 0 {
            return Ok(());
        }
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT INTO bot_stats (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = value + excluded.value",
            params![key, delta],
        )?;
        Ok(())
    }

    #[allow(dead_code)]
    pub async fn get_stat(&self, key: &str) -> Result<i64> {
        let conn = self.conn.lock().await;
        let value = conn
            .query_row(
                "SELECT value FROM bot_stats WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(0);
        Ok(value)
    }

    pub async fn all_stats(&self) -> Result<HashMap<String, i64>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare("SELECT key, value FROM bot_stats")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        let mut out = HashMap::new();
        for row in rows {
            let (key, value) = row?;
            out.insert(key, value);
        }
        Ok(out)
    }

    pub async fn bump_command(&self, command: &str, now: i64) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT INTO command_usage (command, count, last_used_at) VALUES (?1, 1, ?2)
             ON CONFLICT(command) DO UPDATE SET count = count + 1, last_used_at = excluded.last_used_at",
            params![command, now],
        )?;
        Ok(())
    }

    pub async fn top_commands(&self, limit: i64) -> Result<Vec<(String, i64)>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT command, count FROM command_usage ORDER BY count DESC, command ASC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub async fn table_counts(&self) -> Result<HashMap<String, i64>> {
        let conn = self.conn.lock().await;
        let tables = [
            "polls",
            "reminders",
            "todos",
            "notes",
            "trivia_sessions",
            "trivia_scores",
            "rps_stats",
            "game_stats",
            "wyr_votes",
            "command_usage",
        ];
        let mut out = HashMap::new();
        for table in tables {
            let count: i64 =
                conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get(0)
                })?;
            out.insert(table.to_string(), count);
        }
        Ok(out)
    }

    // ---------- settings & audit ----------

    pub async fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().await;
        let value = conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value)
    }

    pub async fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, chrono::Utc::now().timestamp()],
        )?;
        Ok(())
    }

    pub async fn add_audit(&self, actor: &str, action: &str, detail: &str) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute(
            "INSERT INTO audit_log (actor, action, detail, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![actor, action, detail, chrono::Utc::now().timestamp()],
        )?;
        Ok(())
    }

    pub async fn list_audit(&self, limit: i64) -> Result<Vec<AuditEntry>> {
        let conn = self.conn.lock().await;
        let mut stmt = conn.prepare(
            "SELECT id, actor, action, detail, created_at FROM audit_log ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit.clamp(1, 500)], |row| {
            Ok(AuditEntry {
                id: row.get(0)?,
                actor: row.get(1)?,
                action: row.get(2)?,
                detail: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }
}

fn map_reminder(row: &rusqlite::Row<'_>) -> rusqlite::Result<Reminder> {
    Ok(Reminder {
        id: row.get(0)?,
        user_id: row.get(1)?,
        username: row.get(2)?,
        channel_id: row.get(3)?,
        server_id: row.get(4)?,
        text: row.get(5)?,
        due_at: row.get(6)?,
        created_at: row.get(7)?,
        status: row.get(8)?,
        attempts: row.get::<_, i64>(9)? as u32,
    })
}

fn map_note(row: &rusqlite::Row<'_>) -> rusqlite::Result<Note> {
    Ok(Note {
        id: row.get(0)?,
        user_id: row.get(1)?,
        title: row.get(2)?,
        body: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

fn map_rps(row: &rusqlite::Row<'_>) -> rusqlite::Result<RpsStats> {
    Ok(RpsStats {
        user_id: row.get(0)?,
        username: row.get(1)?,
        wins: row.get(2)?,
        losses: row.get(3)?,
        ties: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

fn map_game_stats(row: &rusqlite::Row<'_>) -> rusqlite::Result<GameStats> {
    Ok(GameStats {
        user_id: row.get(0)?,
        game: row.get(1)?,
        username: row.get(2)?,
        wins: row.get(3)?,
        losses: row.get(4)?,
        ties: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Note, Poll, Reminder, Store, TodoItem, TriviaSession};
    use std::collections::HashMap;

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("allinone-test-{}-{}.db", name, std::process::id()))
    }

    async fn cleanup(path: &std::path::Path) {
        let _ = tokio::fs::remove_file(path).await;
        let _ = tokio::fs::remove_file(path.with_extension("db-wal")).await;
        let _ = tokio::fs::remove_file(path.with_extension("db-shm")).await;
    }

    #[tokio::test]
    async fn polls_round_trip() {
        let path = temp_path("polls");
        let db = Db::open(&path).await.unwrap();
        let mut poll = Poll {
            id: "abc123".into(),
            channel_id: "chan".into(),
            server_id: Some("srv".into()),
            author_id: "u1".into(),
            author_name: "iker".into(),
            question: "Pizza?".into(),
            options: vec!["Yes".into(), "No".into()],
            votes: HashMap::new(),
            voter_names: HashMap::new(),
            closed: false,
            created_at: 100,
        };
        db.insert_poll(&poll).await.unwrap();
        poll.votes.insert("u2".into(), 1);
        poll.voter_names.insert("u2".into(), "ana".into());
        poll.closed = true;
        db.update_poll(&poll).await.unwrap();
        let loaded = db.get_poll("abc123").await.unwrap().unwrap();
        assert_eq!(loaded.question, "Pizza?");
        assert_eq!(loaded.votes.get("u2"), Some(&1));
        assert!(loaded.closed);
        assert!(db.get_poll("missing").await.unwrap().is_none());
        cleanup(&path).await;
    }

    #[tokio::test]
    async fn reminders_round_trip() {
        let path = temp_path("reminders");
        let db = Db::open(&path).await.unwrap();
        let mut reminder = Reminder {
            id: "r1".into(),
            user_id: "u1".into(),
            username: "iker".into(),
            channel_id: "chan".into(),
            server_id: None,
            text: "Check the oven".into(),
            due_at: 50,
            created_at: 10,
            status: "pending".into(),
            attempts: 0,
        };
        db.insert_reminder(&reminder).await.unwrap();
        assert_eq!(db.due_reminders(100).await.unwrap().len(), 1);
        assert_eq!(db.due_reminders(40).await.unwrap().len(), 0);
        assert_eq!(db.pending_reminders("u1").await.unwrap().len(), 1);
        reminder.status = "fired".into();
        db.update_reminder(&reminder).await.unwrap();
        assert_eq!(db.pending_reminders("u1").await.unwrap().len(), 0);
        assert_eq!(db.prune_reminders(100).await.unwrap(), 1);
        cleanup(&path).await;
    }

    #[tokio::test]
    async fn todos_round_trip() {
        let path = temp_path("todos");
        let db = Db::open(&path).await.unwrap();
        let item = TodoItem {
            id: "t1".into(),
            text: "Buy milk".into(),
            done: false,
            created_at: 1,
        };
        db.add_todo("u1", &item).await.unwrap();
        assert_eq!(db.list_todos("u1").await.unwrap().len(), 1);
        assert!(db.set_todo_done("u1", "t1", true).await.unwrap());
        assert!(db.list_todos("u1").await.unwrap()[0].done);
        assert_eq!(db.clear_todos("u1", false).await.unwrap(), 1);
        assert!(db.list_todos("u1").await.unwrap().is_empty());
        db.add_todo("u1", &item).await.unwrap();
        assert!(db.remove_todo("u1", "t1").await.unwrap());
        assert!(!db.remove_todo("u1", "t1").await.unwrap());
        cleanup(&path).await;
    }

    #[tokio::test]
    async fn notes_round_trip() {
        let path = temp_path("notes");
        let db = Db::open(&path).await.unwrap();
        let note = Note {
            id: "n1".into(),
            user_id: "u1".into(),
            title: "Deploy".into(),
            body: "Run tests".into(),
            created_at: 1,
            updated_at: 2,
        };
        db.add_note(&note).await.unwrap();
        assert_eq!(db.list_notes("u1").await.unwrap().len(), 1);
        assert_eq!(
            db.get_note("u1", "n1").await.unwrap().unwrap().title,
            "Deploy"
        );
        assert!(db.get_note("u2", "n1").await.unwrap().is_none());
        assert!(db.remove_note("u1", "n1").await.unwrap());
        db.add_note(&note).await.unwrap();
        assert_eq!(db.clear_notes("u1").await.unwrap(), 1);
        cleanup(&path).await;
    }

    #[tokio::test]
    async fn trivia_and_rps_round_trip() {
        let path = temp_path("games");
        let db = Db::open(&path).await.unwrap();
        let session = TriviaSession {
            user_id: "u1".into(),
            question_idx: 3,
            score: 2,
            streak: 1,
            best_streak: 2,
            asked: 4,
            answered: true,
            finished: false,
            recorded: false,
            topic: "space".into(),
            started_at: 10,
        };
        db.save_trivia_session(&session).await.unwrap();
        let loaded = db.get_trivia_session("u1").await.unwrap().unwrap();
        assert_eq!(loaded.question_idx, 3);
        assert_eq!(loaded.score, 2);
        assert!(loaded.answered);
        db.record_trivia_game("u1", "iker", 3, 5, 2, 100)
            .await
            .unwrap();
        db.record_trivia_game("u1", "iker", 4, 5, 4, 200)
            .await
            .unwrap();
        let top = db.top_trivia(10).await.unwrap();
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].best_score, 4);
        assert_eq!(top[0].best_streak, 4);
        assert_eq!(top[0].games_played, 2);
        assert_eq!(top[0].total_correct, 7);
        assert_eq!(top[0].total_asked, 10);

        let stats = db.record_rps("u1", "iker", "win", 1).await.unwrap();
        assert_eq!(stats.wins, 1);
        let stats = db.record_rps("u1", "iker", "loss", 2).await.unwrap();
        assert_eq!(stats.losses, 1);
        let stats = db.record_rps("u1", "iker", "tie", 3).await.unwrap();
        assert_eq!(stats.ties, 1);
        assert_eq!(stats.played(), 3);
        assert_eq!(stats.win_rate(), 33);
        assert_eq!(db.top_rps(10).await.unwrap().len(), 1);
        cleanup(&path).await;
    }

    #[tokio::test]
    async fn game_sessions_round_trip() {
        let path = temp_path("games2");
        let db = Db::open(&path).await.unwrap();

        let stats = db
            .record_game("u1", "iker", "tictactoe", "win", 10)
            .await
            .unwrap();
        assert_eq!(stats.wins, 1);
        let stats = db
            .record_game("u1", "iker", "tictactoe", "tie", 20)
            .await
            .unwrap();
        assert_eq!(stats.ties, 1);
        assert_eq!(stats.played(), 2);
        assert_eq!(stats.win_rate(), 50);
        assert_eq!(
            db.get_game_stats("u1", "tictactoe")
                .await
                .unwrap()
                .unwrap()
                .wins,
            1
        );
        assert!(
            db.get_game_stats("u1", "blackjack")
                .await
                .unwrap()
                .is_none()
        );

        let hangman = HangmanSession {
            user_id: "u1".into(),
            word: "RUST".into(),
            hint: "Language".into(),
            guessed: "rs".into(),
            wrong: 1,
            finished: false,
            won: false,
            started_at: 5,
        };
        db.save_hangman(&hangman).await.unwrap();
        let loaded = db.get_hangman("u1").await.unwrap().unwrap();
        assert_eq!(loaded.word, "RUST");
        assert_eq!(loaded.wrong, 1);
        assert!(!loaded.finished);

        let ttt = TicTacToeSession {
            user_id: "u1".into(),
            board: "X..O.....".into(),
            finished: false,
            started_at: 6,
        };
        db.save_ttt(&ttt).await.unwrap();
        assert_eq!(db.get_ttt("u1").await.unwrap().unwrap().board, "X..O.....");

        let bj = BlackjackSession {
            user_id: "u1".into(),
            deck: "AS,KD".into(),
            player: "10H,7C".into(),
            dealer: "9S,8D".into(),
            finished: false,
            started_at: 7,
        };
        db.save_blackjack(&bj).await.unwrap();
        let loaded = db.get_blackjack("u1").await.unwrap().unwrap();
        assert_eq!(loaded.player, "10H,7C");
        assert_eq!(loaded.dealer, "9S,8D");

        let guess = GuessSession {
            user_id: "u1".into(),
            target: 42,
            attempts: 3,
            finished: false,
            started_at: 8,
        };
        db.save_guess(&guess).await.unwrap();
        let loaded = db.get_guess("u1").await.unwrap().unwrap();
        assert_eq!(loaded.target, 42);
        assert_eq!(loaded.attempts, 3);

        assert_eq!(db.wyr_vote(1, 0).await.unwrap(), (1, 0));
        assert_eq!(db.wyr_vote(1, 1).await.unwrap(), (1, 1));
        assert_eq!(db.wyr_vote(1, 0).await.unwrap(), (2, 1));
        assert_eq!(db.wyr_total().await.unwrap(), 3);

        db.record_game("u2", "ana", "tictactoe", "win", 30)
            .await
            .unwrap();
        let top = db.top_game("tictactoe", 10).await.unwrap();
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].username, "ana");
        assert_eq!(top[1].username, "iker");
        let (wins, losses, ties) = db.game_totals().await.unwrap();
        assert_eq!((wins, losses, ties), (2, 0, 1));
        cleanup(&path).await;
    }

    #[tokio::test]
    async fn stats_and_legacy_import() {
        let path = temp_path("stats");
        let db = Db::open(&path).await.unwrap();
        assert!(db.is_empty().await.unwrap());
        db.bump_stat("commands_run", 2).await.unwrap();
        db.bump_stat("commands_run", 3).await.unwrap();
        assert_eq!(db.get_stat("commands_run").await.unwrap(), 5);
        db.bump_command("poll", 100).await.unwrap();
        db.bump_command("poll", 200).await.unwrap();
        db.bump_command("ping", 300).await.unwrap();
        let top = db.top_commands(5).await.unwrap();
        assert_eq!(top[0], ("poll".to_string(), 2));
        assert_eq!(top[1], ("ping".to_string(), 1));

        let mut legacy = Store::default();
        legacy.polls.insert(
            "old".into(),
            Poll {
                id: "old".into(),
                channel_id: "c".into(),
                author_id: "u".into(),
                author_name: "iker".into(),
                question: "Legacy?".into(),
                options: vec!["A".into(), "B".into()],
                created_at: 1,
                ..Default::default()
            },
        );
        legacy.reminders.push(Reminder {
            id: "oldr".into(),
            user_id: "u".into(),
            username: "iker".into(),
            channel_id: "c".into(),
            text: "Legacy reminder".into(),
            due_at: 9999999999,
            created_at: 1,
            status: "pending".into(),
            ..Default::default()
        });
        legacy.todos.insert(
            "u".into(),
            vec![TodoItem {
                id: "oldt".into(),
                text: "Legacy todo".into(),
                done: false,
                created_at: 1,
            }],
        );
        legacy.stats.commands_run = 7;
        db.import_legacy(&legacy).await.unwrap();
        assert!(!db.is_empty().await.unwrap());
        assert!(db.get_poll("old").await.unwrap().is_some());
        assert_eq!(db.pending_reminders("u").await.unwrap().len(), 1);
        assert_eq!(db.list_todos("u").await.unwrap().len(), 1);
        assert_eq!(db.get_stat("commands_run").await.unwrap(), 12);
        cleanup(&path).await;
    }

    #[tokio::test]
    async fn settings_and_audit_round_trip() {
        let path = temp_path("settings");
        let db = Db::open(&path).await.unwrap();
        assert!(db.get_setting("site_config").await.unwrap().is_none());
        db.set_setting("site_config", "{\"ok\":true}")
            .await
            .unwrap();
        assert_eq!(
            db.get_setting("site_config").await.unwrap().as_deref(),
            Some("{\"ok\":true}")
        );
        db.set_setting("site_config", "{\"ok\":false}")
            .await
            .unwrap();
        assert_eq!(
            db.get_setting("site_config").await.unwrap().as_deref(),
            Some("{\"ok\":false}")
        );
        db.add_audit("admin", "login", "ok").await.unwrap();
        db.add_audit("admin", "config_update", "site, bot")
            .await
            .unwrap();
        let entries = db.list_audit(10).await.unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].action, "config_update");
        assert_eq!(entries[1].actor, "admin");
        cleanup(&path).await;
    }
}
