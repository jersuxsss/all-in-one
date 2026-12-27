use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::store::GuessSession;
use crate::ui::{BRAND, GREEN, MessagePayload, PURPLE, error_card};
use anyhow::Result;
use chrono::Utc;
use rand::Rng;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "guess",
        about: "Guess the secret number between 1 and 100",
        usage: "/guess [number:<1-100>]",
        example: "/guess number:50",
        category: Category::Interactive,
        options: vec![CommandOptionDef::number(
            "number",
            "Your guess between 1 and 100 (leave empty to start a new game)",
            false,
        )],
        handler,
    }
}

fn new_session(user_id: &str) -> GuessSession {
    let target = rand::thread_rng().gen_range(1..=100);
    GuessSession {
        user_id: user_id.to_string(),
        target,
        attempts: 0,
        finished: false,
        started_at: Utc::now().timestamp(),
    }
}

fn start_payload(wins: i64) -> MessagePayload {
    let card = Card::new("🔢 Guess the Number")
        .text("I'm thinking of a number between 1 and 100. Use /guess number:N to make a guess!")
        .color(PURPLE)
        .field("Wins", wins.to_string())
        .footer("All In One · guess the number");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary("guess:new", "🔄 New game"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

fn hint_payload(guess: i64, attempts: u32, higher: bool, wins: i64) -> MessagePayload {
    let (title, text) = if higher {
        (
            "📈 Higher!",
            format!("{guess} is too low. Try a bigger number."),
        )
    } else {
        (
            "📉 Lower!",
            format!("{guess} is too high. Try a smaller number."),
        )
    };
    let card = Card::new("🔢 Guess the Number")
        .text(text)
        .color(BRAND)
        .field("Result", title)
        .field("Guesses so far", attempts.to_string())
        .field("Wins", wins.to_string())
        .footer("All In One · guess the number");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary("guess:new", "🔄 New game"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

fn win_payload(target: i64, attempts: u32, wins: i64) -> MessagePayload {
    let card = Card::new("🎉 Correct!")
        .text(format!(
            "It was {target}! You got it in {attempts} guess{}.",
            if attempts == 1 { "" } else { "es" }
        ))
        .color(GREEN)
        .field("Number", target.to_string())
        .field("Guesses", attempts.to_string())
        .field("Wins", wins.to_string())
        .footer("All In One · guess the number");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary("guess:new", "🔄 Play again"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let wins = ctx
            .bot
            .db
            .get_game_stats(&ctx.user.id, "guess")
            .await?
            .map(|s| s.wins)
            .unwrap_or(0);
        let Some(number) = ctx.arg_i64("number") else {
            let session = new_session(&ctx.user.id);
            ctx.bot.db.save_guess(&session).await?;
            ctx.reply(start_payload(wins)).await?;
            return Ok(());
        };
        if !(1..=100).contains(&number) {
            ctx.reply(MessagePayload::new().card(error_card(
                "Pick a number between 1 and 100",
                "Try /guess number:50",
            )))
            .await?;
            return Ok(());
        }
        let mut session = match ctx.bot.db.get_guess(&ctx.user.id).await? {
            Some(s) if !s.finished => s,
            _ => new_session(&ctx.user.id),
        };
        session.attempts += 1;
        if number == session.target {
            session.finished = true;
            ctx.bot.db.save_guess(&session).await?;
            let stats = ctx
                .bot
                .db
                .record_game(
                    &ctx.user.id,
                    &ctx.user.handle(),
                    "guess",
                    "win",
                    Utc::now().timestamp(),
                )
                .await?;
            let _ = ctx.bot.db.bump_stat("guess_wins", 1).await;
            ctx.reply(win_payload(session.target, session.attempts, stats.wins))
                .await?;
        } else {
            ctx.bot.db.save_guess(&session).await?;
            ctx.reply(hint_payload(
                number,
                session.attempts,
                number < session.target,
                wins,
            ))
            .await?;
        }
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    if parts.get(1).copied() == Some("new") {
        let wins = ctx
            .bot
            .db
            .get_game_stats(&ctx.user.id, "guess")
            .await?
            .map(|s| s.wins)
            .unwrap_or(0);
        let session = new_session(&ctx.user.id);
        ctx.bot.db.save_guess(&session).await?;
        ctx.update(start_payload(wins)).await?;
    }
    Ok(())
}
