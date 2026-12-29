use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::store::RpsStats;
use crate::ui::{AMBER, BRAND, GREEN, MessagePayload, RED};
use anyhow::Result;
use chrono::Utc;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

const MOVES: [&str; 3] = ["rock", "paper", "scissors"];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "rps",
        about: "Play Rock Paper Scissors against All In One with live stats",
        usage: "/rps",
        example: "/rps",
        category: Category::Interactive,
        options: vec![],
        handler,
    }
}

fn emoji(m: &str) -> &'static str {
    match m {
        "rock" => "🪨",
        "paper" => "📄",
        _ => "✂️",
    }
}

fn label(m: &str) -> &'static str {
    match m {
        "rock" => "Rock",
        "paper" => "Paper",
        _ => "Scissors",
    }
}

fn beats(a: &str, b: &str) -> bool {
    (a == "rock" && b == "scissors")
        || (a == "paper" && b == "rock")
        || (a == "scissors" && b == "paper")
}

fn record_text(stats: Option<&RpsStats>) -> String {
    match stats {
        Some(s) => format!(
            "{}W · {}L · {}T ({}%)",
            s.wins,
            s.losses,
            s.ties,
            s.win_rate()
        ),
        None => "No games yet".to_string(),
    }
}

fn pick_payload(stats: Option<&RpsStats>) -> MessagePayload {
    let card = Card::new("✊✋✌️ Rock Paper Scissors")
        .text("Pick your move and see if you can beat All In One.")
        .color(BRAND)
        .field("Your record", record_text(stats))
        .field(
            "Games played",
            stats.map(|s| s.played()).unwrap_or(0).to_string(),
        )
        .field(
            "Win rate",
            format!("{}%", stats.map(|s| s.win_rate()).unwrap_or(0)),
        )
        .field(
            "Rules",
            "Rock beats Scissors · Scissors beats Paper · Paper beats Rock",
        )
        .footer("All In One · rock paper scissors");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary("rps:play:rock", "🪨 Rock"),
        Button::action("rps:play:paper", "📄 Paper"),
        Button::action("rps:play:scissors", "✂️ Scissors"),
        Button::action("rps:top", "🏆 Leaderboard"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

fn result_payload(player: &str, bot: &str, outcome: &str, stats: &RpsStats) -> MessagePayload {
    let (title, text, color) = match outcome {
        "win" => (
            "🎉 You win!",
            format!(
                "{} {} beats {} {}.",
                emoji(player),
                label(player),
                emoji(bot),
                label(bot)
            ),
            GREEN,
        ),
        "loss" => (
            "😅 You lose!",
            format!(
                "{} {} beats {} {}.",
                emoji(bot),
                label(bot),
                emoji(player),
                label(player)
            ),
            RED,
        ),
        _ => (
            "🤝 It's a tie!",
            format!("We both picked {} {}.", emoji(player), label(player)),
            AMBER,
        ),
    };
    let card = Card::new("✊✋✌️ Rock Paper Scissors")
        .text(text)
        .color(color)
        .field("Your move", format!("{} {}", emoji(player), label(player)))
        .field("All In One", format!("{} {}", emoji(bot), label(bot)))
        .field("Result", title)
        .field("Your record", record_text(Some(stats)))
        .field("Games played", stats.played().to_string())
        .field("Win rate", format!("{}%", stats.win_rate()))
        .footer("All In One · rock paper scissors");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary("rps:again", "🔁 Play again"),
        Button::action("rps:top", "🏆 Leaderboard"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

async fn top_payload(ctx: &Ctx) -> MessagePayload {
    let top = ctx.bot.db.top_rps(10).await.unwrap_or_default();
    let mine = ctx.bot.db.get_rps(&ctx.user.id).await.ok().flatten();
    let mut card = Card::new("🏆 RPS Leaderboard")
        .text("Top players by wins.")
        .color(AMBER)
        .field("Your record", record_text(mine.as_ref()));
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
    card = card
        .field("Players", top.len().to_string())
        .footer("All In One · rock paper scissors");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary("rps:again", "✊ Play RPS"),
        Button::action("rps:top", "🔄 Refresh"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let stats = ctx.bot.db.get_rps(&ctx.user.id).await?;
        ctx.reply(pick_payload(stats.as_ref())).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    match parts.get(1).copied().unwrap_or("") {
        "play" => {
            let player = parts.get(2).copied().unwrap_or("");
            if !MOVES.contains(&player) {
                return Ok(());
            }
            let bot = MOVES[rand::rng().random_range(0..MOVES.len())];
            let outcome = if player == bot {
                "tie"
            } else if beats(player, bot) {
                "win"
            } else {
                "loss"
            };
            let stats = ctx
                .bot
                .db
                .record_rps(
                    &ctx.user.id,
                    &ctx.user.handle(),
                    outcome,
                    Utc::now().timestamp(),
                )
                .await?;
            let _ = ctx.bot.db.bump_stat("rps_games", 1).await;
            ctx.update(result_payload(player, bot, outcome, &stats))
                .await?;
        }
        "again" => {
            let stats = ctx.bot.db.get_rps(&ctx.user.id).await?;
            ctx.update(pick_payload(stats.as_ref())).await?;
        }
        "top" => {
            ctx.update(top_payload(&ctx).await).await?;
        }
        _ => {}
    }
    Ok(())
}
