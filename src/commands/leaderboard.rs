use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::image::{LeaderboardEntry, render_leaderboard};
use crate::model::{Button, Card, CommandOptionDef, Menu};
use crate::ui::{AMBER, BLUE, BRAND, GREEN, MessagePayload, PURPLE, TEAL};
use anyhow::Result;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

const BOARDS: &[(&str, &str)] = &[
    ("trivia", "🧠 Trivia"),
    ("rps", "✊ RPS"),
    ("tictactoe", "⭕ Tic-Tac-Toe"),
    ("blackjack", "🃏 Blackjack"),
    ("hangman", "🔤 Hangman"),
    ("guess", "🔢 Guess"),
    ("slot", "🎰 Slots"),
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "leaderboard",
        about: "See the top players for trivia, RPS and every game",
        usage: "/leaderboard [board:<trivia|rps|tictactoe|blackjack|hangman|guess|slot>]",
        example: "/leaderboard board:trivia",
        category: Category::Interactive,
        options: vec![CommandOptionDef::text(
            "board",
            "Which leaderboard: trivia, rps, tictactoe, blackjack, hangman, guess or slot (default trivia)",
            false,
        )
        .with_choices(&["trivia", "rps", "tictactoe", "blackjack", "hangman", "guess", "slot"])],
        handler,
    }
}

fn normalize(board: &str) -> &'static str {
    let lower = board.trim().to_lowercase();
    BOARDS
        .iter()
        .find(|(key, _)| *key == lower)
        .map(|(key, _)| *key)
        .unwrap_or("trivia")
}

fn board_title(board: &str) -> &'static str {
    match board {
        "rps" => "Rock Paper Scissors",
        "tictactoe" => "Tic-Tac-Toe",
        "blackjack" => "Blackjack",
        "hangman" => "Hangman",
        "guess" => "Guess the Number",
        "slot" => "Slots",
        _ => "Trivia",
    }
}

fn board_color(board: &str) -> &'static str {
    match board {
        "rps" => AMBER,
        "tictactoe" => BRAND,
        "blackjack" => GREEN,
        "hangman" => PURPLE,
        "guess" => TEAL,
        "slot" => AMBER,
        _ => BLUE,
    }
}

fn board_menu() -> Menu {
    let mut menu = Menu::new("leaderboard:pick", "Pick a leaderboard");
    for (key, label) in BOARDS {
        menu = menu.choice(*key, *label);
    }
    menu
}

fn board_buttons(board: &str) -> Vec<Button> {
    vec![
        Button::action("leaderboard:trivia", "🧠 Trivia"),
        Button::action("leaderboard:rps", "✊ RPS"),
        Button::action("leaderboard:random", "🎲 Random"),
        Button::action(format!("leaderboard:image:{board}"), "🖼️ Image"),
        Button::action("help:page:2", "ℹ️ Help"),
    ]
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let board = ctx.arg_str("board").unwrap_or_else(|| "trivia".to_string());
        let payload = build_payload(&ctx, &board).await;
        ctx.reply(payload).await?;
        Ok(())
    })
}

async fn build_payload(ctx: &Ctx, board: &str) -> MessagePayload {
    let board = normalize(board);
    let buttons = board_buttons(board);
    let menu = board_menu();
    if board == "rps" {
        let top = ctx.bot.db.top_rps(10).await.unwrap_or_default();
        let mut card = Card::new("🏆 Leaderboard · Rock Paper Scissors")
            .text("Top players by wins.")
            .color(AMBER);
        if top.is_empty() {
            card = card.field("No players yet", "Be the first with /rps!");
        }
        for (i, stats) in top.iter().enumerate() {
            let medal = match i {
                0 => "🥇",
                1 => "🥈",
                2 => "🥉",
                _ => "",
            };
            card = card.field(
                format!("{}{}. {}", medal, i + 1, stats.username),
                format!(
                    "{}W · {}L · {}T · {}% win rate",
                    stats.wins,
                    stats.losses,
                    stats.ties,
                    stats.win_rate()
                ),
            );
        }
        let rank = top
            .iter()
            .position(|s| s.user_id == ctx.user.id)
            .map(|i| format!("#{} · {} wins", i + 1, top[i].wins))
            .unwrap_or_else(|| "Not in the top 10 yet".to_string());
        card = card
            .field("Your rank", rank)
            .field("Players listed", top.len().to_string())
            .footer("All In One · leaderboard");
        return MessagePayload::new().card(card).buttons(buttons).menu(menu);
    }
    if board == "trivia" {
        let top = ctx.bot.db.top_trivia(10).await.unwrap_or_default();
        let mut card = Card::new("🏆 Leaderboard · Trivia")
            .text("Top players by best score.")
            .color(BLUE);
        if top.is_empty() {
            card = card.field("No players yet", "Be the first with /trivia!");
        }
        for (i, score) in top.iter().enumerate() {
            let medal = match i {
                0 => "🥇",
                1 => "🥈",
                2 => "🥉",
                _ => "",
            };
            let accuracy = if score.total_asked > 0 {
                (score.total_correct * 100) / score.total_asked
            } else {
                0
            };
            card = card.field(
                format!("{}{}. {}", medal, i + 1, score.username),
                format!(
                    "Best score {} · Best streak {} · {} game(s) · {}% accuracy",
                    score.best_score, score.best_streak, score.games_played, accuracy
                ),
            );
        }
        let rank = top
            .iter()
            .position(|s| s.user_id == ctx.user.id)
            .map(|i| format!("#{} · best score {}", i + 1, top[i].best_score))
            .unwrap_or_else(|| "Not in the top 10 yet".to_string());
        card = card
            .field("Your rank", rank)
            .field("Players listed", top.len().to_string())
            .footer("All In One · leaderboard");
        return MessagePayload::new().card(card).buttons(buttons).menu(menu);
    }
    let top = ctx.bot.db.top_game(board, 10).await.unwrap_or_default();
    let mut card = Card::new(format!("🏆 Leaderboard · {}", board_title(board)))
        .text("Top players by wins.")
        .color(board_color(board));
    if top.is_empty() {
        card = card.field("No players yet", format!("Be the first with /{board}!"));
    }
    for (i, stats) in top.iter().enumerate() {
        let medal = match i {
            0 => "🥇",
            1 => "🥈",
            2 => "🥉",
            _ => "",
        };
        card = card.field(
            format!("{}{}. {}", medal, i + 1, stats.username),
            format!(
                "{}W · {}L · {}T · {}% win rate",
                stats.wins,
                stats.losses,
                stats.ties,
                stats.win_rate()
            ),
        );
    }
    let rank = top
        .iter()
        .position(|s| s.user_id == ctx.user.id)
        .map(|i| format!("#{} · {} wins", i + 1, top[i].wins))
        .unwrap_or_else(|| "Not in the top 10 yet".to_string());
    card = card
        .field("Your rank", rank)
        .field("Players listed", top.len().to_string())
        .footer("All In One · leaderboard");
    MessagePayload::new().card(card).buttons(buttons).menu(menu)
}

async fn render_board(ctx: &Ctx, board: &str) -> (MessagePayload, Vec<u8>) {
    let board = normalize(board);
    let (title, subtitle, entries) = if board == "rps" {
        let top = ctx.bot.db.top_rps(10).await.unwrap_or_default();
        let max = top.iter().map(|s| s.wins).max().unwrap_or(1).max(1);
        let entries: Vec<LeaderboardEntry> = top
            .iter()
            .enumerate()
            .map(|(i, stats)| LeaderboardEntry {
                rank: i + 1,
                name: stats.username.clone(),
                value: format!("{}W", stats.wins),
                detail: format!(
                    "{}L · {}T · {}% win rate",
                    stats.losses,
                    stats.ties,
                    stats.win_rate()
                ),
                fraction: stats.wins as f32 / max as f32,
            })
            .collect();
        (
            "Rock Paper Scissors".to_string(),
            "Top players by wins".to_string(),
            entries,
        )
    } else if board == "trivia" {
        let top = ctx.bot.db.top_trivia(10).await.unwrap_or_default();
        let max = top.iter().map(|s| s.best_score).max().unwrap_or(1).max(1);
        let entries: Vec<LeaderboardEntry> = top
            .iter()
            .enumerate()
            .map(|(i, score)| {
                let accuracy = if score.total_asked > 0 {
                    (score.total_correct * 100) / score.total_asked
                } else {
                    0
                };
                LeaderboardEntry {
                    rank: i + 1,
                    name: score.username.clone(),
                    value: format!("{}", score.best_score),
                    detail: format!(
                        "Best streak {} · {} games · {}% accuracy",
                        score.best_streak, score.games_played, accuracy
                    ),
                    fraction: score.best_score as f32 / max as f32,
                }
            })
            .collect();
        (
            "Trivia".to_string(),
            "Top players by best score".to_string(),
            entries,
        )
    } else {
        let top = ctx.bot.db.top_game(board, 10).await.unwrap_or_default();
        let max = top.iter().map(|s| s.wins).max().unwrap_or(1).max(1);
        let entries: Vec<LeaderboardEntry> = top
            .iter()
            .enumerate()
            .map(|(i, stats)| LeaderboardEntry {
                rank: i + 1,
                name: stats.username.clone(),
                value: format!("{}W", stats.wins),
                detail: format!(
                    "{}L · {}T · {}% win rate",
                    stats.losses,
                    stats.ties,
                    stats.win_rate()
                ),
                fraction: stats.wins as f32 / max as f32,
            })
            .collect();
        (
            board_title(board).to_string(),
            "Top players by wins".to_string(),
            entries,
        )
    };
    let png = render_leaderboard(&title, &subtitle, &entries);
    let card = Card::new(format!("🖼️ Leaderboard · {title}"))
        .text("A shareable image of the leaderboard.")
        .color(board_color(board))
        .footer("All In One · leaderboard");
    let payload = MessagePayload::new()
        .card(card)
        .buttons(board_buttons(board))
        .menu(board_menu());
    (payload, png)
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    match parts.get(1).copied().unwrap_or("") {
        "pick" => {
            let board = ctx.values.first().cloned().unwrap_or_default();
            ctx.update(build_payload(&ctx, &board).await).await?;
        }
        "trivia" => {
            ctx.update(build_payload(&ctx, "trivia").await).await?;
        }
        "rps" => {
            ctx.update(build_payload(&ctx, "rps").await).await?;
        }
        "random" => {
            let board = {
                let mut rng = rand::rng();
                BOARDS[rng.random_range(0..BOARDS.len())].0
            };
            ctx.update(build_payload(&ctx, board).await).await?;
        }
        "image" => {
            let board = parts.get(2).copied().unwrap_or("trivia");
            let (payload, png) = render_board(&ctx, board).await;
            ctx.reply_with_image(payload, "leaderboard.png", png)
                .await?;
        }
        _ => {}
    }
    Ok(())
}
