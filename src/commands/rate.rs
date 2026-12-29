use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{AMBER, MessagePayload};
use crate::util::truncate;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "rate",
        about: "Get a fun, deterministic rating for anything",
        usage: "/rate thing:<pizza>",
        example: "/rate thing:Pineapple pizza",
        category: Category::QuickFun,
        options: vec![CommandOptionDef::text("thing", "What should I rate?", true)],
        handler,
    }
}

fn stable_hash(input: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn verdict(score: u64) -> &'static str {
    match score {
        0..=19 => "Not great 👎",
        20..=39 => "Meh 😐",
        40..=59 => "Decent 🙂",
        60..=79 => "Pretty good 👍",
        _ => "Amazing! 🌟",
    }
}

fn stars(score: u64) -> String {
    let filled = ((score + 10) / 20).min(5) as usize;
    format!("{}{}", "★".repeat(filled), "☆".repeat(5 - filled))
}

fn review(score: u64) -> &'static str {
    match score {
        0..=19 => "Would not recommend. Maybe next time!",
        20..=39 => "It's okay, but nothing special.",
        40..=59 => "Worth a try if you're curious.",
        60..=79 => "Solid pick — would recommend to a friend.",
        _ => "An absolute must-try. 10/10!",
    }
}

fn payload(thing: &str) -> MessagePayload {
    let score = stable_hash(&thing.trim().to_lowercase()) % 101;
    let card = Card::new("⭐ Rate Anything")
        .text(format!("Rating: {}", truncate(thing, 120)))
        .color(AMBER)
        .field("Rating", format!("{score}/100"))
        .field("Stars", stars(score))
        .field("Verdict", verdict(score))
        .field("Review", review(score))
        .field("Thing", truncate(thing, 120))
        .footer("All In One · rate");
    let mut buttons = vec![Button::action("help:page:3", "ℹ️ Help")];
    if thing.chars().count() <= 80 {
        buttons.insert(
            0,
            Button::primary(format!("rate:again:{thing}"), "⭐ Rate again"),
        );
    }
    MessagePayload::new().card(card).buttons(buttons)
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let thing = ctx
            .arg_str("thing")
            .unwrap_or_else(|| "everything".to_string());
        ctx.reply(payload(&thing)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(3, ':').collect();
    if parts.get(1).copied() == Some("again") {
        let thing = parts.get(2).copied().unwrap_or("everything");
        ctx.update(payload(thing)).await?;
    }
    Ok(())
}
