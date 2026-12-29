use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::store::GameStats;
use crate::ui::{AMBER, BRAND, GREEN, MessagePayload, RED};
use anyhow::Result;
use chrono::Utc;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

const SYMBOLS: [&str; 6] = ["🍒", "🍋", "🔔", "⭐", "💎", "7️⃣"];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "slot",
        about: "Spin the slot machine and test your luck",
        usage: "/slot",
        example: "/slot",
        category: Category::Interactive,
        options: vec![],
        handler,
    }
}

fn record_text(stats: Option<&GameStats>) -> String {
    match stats {
        Some(s) => format!(
            "{} spins · {} wins · {}% win rate",
            s.played(),
            s.wins,
            s.win_rate()
        ),
        None => "No spins yet".to_string(),
    }
}

fn machine_payload(stats: Option<&GameStats>) -> MessagePayload {
    let card = Card::new("🎰 Slot Machine")
        .text("🍒 | 🍋 | 🔔")
        .color(BRAND)
        .field("Status", "Press Spin to try your luck!")
        .field("Your record", record_text(stats))
        .field("Spins", stats.map(|s| s.played()).unwrap_or(0).to_string())
        .field("Wins", stats.map(|s| s.wins).unwrap_or(0).to_string())
        .field(
            "Win rate",
            format!("{}%", stats.map(|s| s.win_rate()).unwrap_or(0)),
        )
        .field(
            "Payouts",
            "Two of a kind = small win · Three of a kind = big win · Triple 7s = jackpot",
        )
        .field("Odds", "Three of a kind: 1 in 36 · Triple 7s: 1 in 216")
        .footer("All In One · slot machine");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary("slot:spin", "🎰 Spin"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

fn spin_payload(reels: [&str; 3], outcome: &str, stats: &GameStats) -> MessagePayload {
    let (title, color) = match outcome {
        "jackpot" => ("💎 JACKPOT! Triple 7s!", AMBER),
        "big" => ("🎉 Big win! Three of a kind!", GREEN),
        "small" => ("✨ Small win! Two of a kind!", GREEN),
        _ => ("😅 No luck this time.", RED),
    };
    let card = Card::new("🎰 Slot Machine")
        .text(format!("{} | {} | {}", reels[0], reels[1], reels[2]))
        .color(color)
        .field("Result", title)
        .field("Your record", record_text(Some(stats)))
        .field("Spins", stats.played().to_string())
        .field("Wins", stats.wins.to_string())
        .field("Win rate", format!("{}%", stats.win_rate()))
        .footer("All In One · slot machine");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary("slot:spin", "🎰 Spin again"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let stats = ctx.bot.db.get_game_stats(&ctx.user.id, "slot").await?;
        ctx.reply(machine_payload(stats.as_ref())).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    if parts.get(1).copied() != Some("spin") {
        return Ok(());
    }
    let reels = {
        let mut rng = rand::rng();
        [
            SYMBOLS[rng.random_range(0..SYMBOLS.len())],
            SYMBOLS[rng.random_range(0..SYMBOLS.len())],
            SYMBOLS[rng.random_range(0..SYMBOLS.len())],
        ]
    };
    let outcome = if reels[0] == reels[1] && reels[1] == reels[2] {
        if reels[0] == "7️⃣" {
            "jackpot"
        } else {
            "big"
        }
    } else if reels[0] == reels[1] || reels[1] == reels[2] || reels[0] == reels[2] {
        "small"
    } else {
        "loss"
    };
    let stats = ctx
        .bot
        .db
        .record_game(
            &ctx.user.id,
            &ctx.user.handle(),
            "slot",
            if outcome == "loss" { "loss" } else { "win" },
            Utc::now().timestamp(),
        )
        .await?;
    let _ = ctx.bot.db.bump_stat("slot_spins", 1).await;
    ctx.update(spin_payload(reels, outcome, &stats)).await?;
    Ok(())
}
