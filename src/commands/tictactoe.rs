use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, Menu};
use crate::store::{GameStats, TicTacToeSession};
use crate::ui::{BRAND, GREEN, MessagePayload, PURPLE, RED, error_card};
use anyhow::Result;
use chrono::Utc;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

const LINES: [[usize; 3]; 8] = [
    [0, 1, 2],
    [3, 4, 5],
    [6, 7, 8],
    [0, 3, 6],
    [1, 4, 7],
    [2, 5, 8],
    [0, 4, 8],
    [2, 4, 6],
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "tictactoe",
        about: "Play Tic-Tac-Toe against All In One with buttons",
        usage: "/tictactoe",
        example: "/tictactoe",
        category: Category::Interactive,
        options: vec![],
        handler,
    }
}

fn parse_board(s: &str) -> [char; 9] {
    let mut board = ['.'; 9];
    for (i, c) in s.chars().take(9).enumerate() {
        if c == 'X' || c == 'O' || c == '.' {
            board[i] = c;
        }
    }
    board
}

fn board_string(board: &[char; 9]) -> String {
    board.iter().collect()
}

fn winner(board: &[char; 9]) -> Option<char> {
    for line in LINES {
        let a = board[line[0]];
        if a != '.' && a == board[line[1]] && a == board[line[2]] {
            return Some(a);
        }
    }
    None
}

fn is_full(board: &[char; 9]) -> bool {
    board.iter().all(|&c| c != '.')
}

fn minimax(board: &mut [char; 9], bot_turn: bool, depth: i32) -> i32 {
    if let Some(w) = winner(board) {
        return if w == 'O' { 10 - depth } else { depth - 10 };
    }
    if is_full(board) {
        return 0;
    }
    if bot_turn {
        let mut best = i32::MIN;
        for i in 0..9 {
            if board[i] == '.' {
                board[i] = 'O';
                best = best.max(minimax(board, false, depth + 1));
                board[i] = '.';
            }
        }
        best
    } else {
        let mut best = i32::MAX;
        for i in 0..9 {
            if board[i] == '.' {
                board[i] = 'X';
                best = best.min(minimax(board, true, depth + 1));
                board[i] = '.';
            }
        }
        best
    }
}

pub fn bot_move(board: &[char; 9]) -> usize {
    let mut best_score = i32::MIN;
    let mut best_moves = Vec::new();
    for i in 0..9 {
        if board[i] == '.' {
            let mut next = *board;
            next[i] = 'O';
            let score = minimax(&mut next, false, 0);
            if score > best_score {
                best_score = score;
                best_moves = vec![i];
            } else if score == best_score {
                best_moves.push(i);
            }
        }
    }
    if best_moves.is_empty() {
        return 0;
    }
    best_moves[rand::rng().random_range(0..best_moves.len())]
}

fn cell_symbol(c: char) -> &'static str {
    match c {
        'X' => "❌",
        'O' => "⭕",
        _ => "⬜",
    }
}

fn board_text(board: &[char; 9]) -> String {
    let mut lines = Vec::new();
    for row in 0..3 {
        let cells: Vec<&str> = (0..3)
            .map(|col| cell_symbol(board[row * 3 + col]))
            .collect();
        lines.push(cells.join(" "));
    }
    lines.join("\n")
}

fn record_text(stats: Option<&GameStats>) -> String {
    match stats {
        Some(s) => format!("{}W · {}L · {}T", s.wins, s.losses, s.ties),
        None => "No games yet".to_string(),
    }
}

fn payload(
    session: &TicTacToeSession,
    stats: Option<&GameStats>,
    status: &str,
    color: &str,
) -> MessagePayload {
    let board = parse_board(&session.board);
    let moves = board.iter().filter(|c| **c != '.').count();
    let card = Card::new("⭕ Tic-Tac-Toe")
        .text(status)
        .color(color)
        .field("Board", board_text(&board))
        .field("You are", "❌ · All In One is ⭕")
        .field("Move", (moves + 1).to_string())
        .field(
            "Games played",
            stats.map(|s| s.played()).unwrap_or(0).to_string(),
        )
        .field(
            "Win rate",
            format!("{}%", stats.map(|s| s.win_rate()).unwrap_or(0)),
        )
        .field("Record", record_text(stats))
        .footer("All In One · tic-tac-toe");
    if session.finished {
        let buttons = vec![
            Button::primary("ttt:new", "🔄 Play again"),
            Button::action("help:page:2", "ℹ️ Help"),
        ];
        return MessagePayload::new().card(card).buttons(buttons);
    }
    let mut menu = Menu::new("ttt:move", "Pick a cell to place your ❌");
    for (i, cell) in board.iter().enumerate() {
        if *cell == '.' {
            menu = menu.choice(i.to_string(), format!("Cell {}", i + 1));
        }
    }
    let buttons = vec![
        Button::action("ttt:new", "🔄 New game"),
        Button::action("help:page:2", "ℹ️ Help"),
    ];
    MessagePayload::new().card(card).buttons(buttons).menu(menu)
}

fn new_session(user_id: &str) -> TicTacToeSession {
    TicTacToeSession {
        user_id: user_id.to_string(),
        board: ".........".to_string(),
        finished: false,
        started_at: Utc::now().timestamp(),
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let session = new_session(&ctx.user.id);
        ctx.bot.db.save_ttt(&session).await?;
        let stats = ctx.bot.db.get_game_stats(&ctx.user.id, "tictactoe").await?;
        ctx.reply(payload(
            &session,
            stats.as_ref(),
            "Your turn! Tap a number to place your ❌.",
            BRAND,
        ))
        .await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    match parts.get(1).copied().unwrap_or("") {
        "new" => {
            let session = new_session(&ctx.user.id);
            ctx.bot.db.save_ttt(&session).await?;
            let stats = ctx.bot.db.get_game_stats(&ctx.user.id, "tictactoe").await?;
            ctx.update(payload(
                &session,
                stats.as_ref(),
                "Your turn! Tap a number to place your ❌.",
                BRAND,
            ))
            .await?;
        }
        "move" => {
            let idx = parts
                .get(2)
                .and_then(|p| p.parse::<usize>().ok())
                .or_else(|| ctx.values.first().and_then(|v| v.parse().ok()))
                .unwrap_or(99);
            if idx >= 9 {
                return Ok(());
            }
            let Some(mut session) = ctx.bot.db.get_ttt(&ctx.user.id).await? else {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "No active game",
                    "Run /tictactoe to start a new one.",
                )))
                .await?;
                return Ok(());
            };
            if session.finished {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "That game already ended",
                    "Run /tictactoe or press Play again.",
                )))
                .await?;
                return Ok(());
            }
            let mut board = parse_board(&session.board);
            if board[idx] != '.' {
                ctx.reply_private(
                    MessagePayload::new()
                        .card(error_card("That cell is taken", "Pick an empty cell.")),
                )
                .await?;
                return Ok(());
            }
            board[idx] = 'X';
            let mut status = String::from("Your turn! Tap a number to place your ❌.");
            let mut color = BRAND.to_string();
            let mut outcome: Option<&str> = None;
            if winner(&board) == Some('X') {
                session.finished = true;
                status = "🎉 You win! Nice moves.".to_string();
                color = GREEN.to_string();
                outcome = Some("win");
            } else if is_full(&board) {
                session.finished = true;
                status = "🤝 It's a draw!".to_string();
                color = PURPLE.to_string();
                outcome = Some("tie");
            } else {
                let bot_idx = bot_move(&board);
                board[bot_idx] = 'O';
                if winner(&board) == Some('O') {
                    session.finished = true;
                    status = "😅 All In One wins this round!".to_string();
                    color = RED.to_string();
                    outcome = Some("loss");
                } else if is_full(&board) {
                    session.finished = true;
                    status = "🤝 It's a draw!".to_string();
                    color = PURPLE.to_string();
                    outcome = Some("tie");
                }
            }
            session.board = board_string(&board);
            ctx.bot.db.save_ttt(&session).await?;
            if let Some(outcome) = outcome {
                let _ = ctx
                    .bot
                    .db
                    .record_game(
                        &ctx.user.id,
                        &ctx.user.handle(),
                        "tictactoe",
                        outcome,
                        Utc::now().timestamp(),
                    )
                    .await;
            }
            let stats = ctx.bot.db.get_game_stats(&ctx.user.id, "tictactoe").await?;
            ctx.update(payload(&session, stats.as_ref(), &status, &color))
                .await?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_winners_and_draws() {
        let board = parse_board("XXXOO....");
        assert_eq!(winner(&board), Some('X'));
        let board = parse_board("OOOXX....");
        assert_eq!(winner(&board), Some('O'));
        let board = parse_board("XOXXOOOXX");
        assert_eq!(winner(&board), None);
        assert!(is_full(&board));
        let board = parse_board("XOXOXOXOX");
        assert_eq!(winner(&board), Some('X'));
    }

    #[test]
    fn bot_blocks_and_never_loses() {
        let board = parse_board("XX.OO....");
        assert_eq!(bot_move(&board), 5);
        let board = parse_board("XX..O....");
        assert_eq!(bot_move(&board), 2);
        let board = parse_board("X...O....");
        let mv = bot_move(&board);
        let mut next = board;
        next[mv] = 'O';
        assert_eq!(winner(&next), None);
    }
}
