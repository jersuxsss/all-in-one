use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, TEAL, error_card};
use anyhow::Result;
use rand::RngExt;
use rand::seq::SliceRandom;
use std::future::Future;
use std::pin::Pin;

const LOWER: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const UPPER: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"!@#$%^&*()-_=+[]{};:,.?";

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "password",
        about: "Generate strong random passwords (only you can see them)",
        usage: "/password [length:<16>] [count:<1-5>]",
        example: "/password length:20 count:3",
        category: Category::Tools,
        options: vec![
            CommandOptionDef::number("length", "Password length, 8-64 (default 16)", false),
            CommandOptionDef::number("count", "How many passwords, 1-5 (default 1)", false),
        ],
        handler,
    }
}

fn generate(length: usize) -> String {
    let mut rng = rand::rng();
    let mut chars: Vec<char> = Vec::with_capacity(length);
    chars.push(LOWER[rng.random_range(0..LOWER.len())] as char);
    chars.push(UPPER[rng.random_range(0..UPPER.len())] as char);
    chars.push(DIGITS[rng.random_range(0..DIGITS.len())] as char);
    chars.push(SYMBOLS[rng.random_range(0..SYMBOLS.len())] as char);
    let all: Vec<u8> = LOWER
        .iter()
        .chain(UPPER.iter())
        .chain(DIGITS.iter())
        .chain(SYMBOLS.iter())
        .copied()
        .collect();
    while chars.len() < length {
        chars.push(all[rng.random_range(0..all.len())] as char);
    }
    chars.shuffle(&mut rng);
    chars.into_iter().collect()
}

fn strength(length: usize) -> &'static str {
    if length >= 24 {
        "Very strong"
    } else if length >= 16 {
        "Strong"
    } else if length >= 12 {
        "Good"
    } else {
        "Fair"
    }
}

fn payload(length: usize, count: usize) -> MessagePayload {
    let mut card = Card::new("🔑 Password Generator")
        .text("Keep these somewhere safe — only you can see this message.")
        .color(TEAL);
    for i in 1..=count {
        card = card.field(format!("Password {i}"), generate(length));
    }
    card = card
        .field("Length", length.to_string())
        .field("Strength", strength(length))
        .footer("All In One · password generator");
    MessagePayload::new()
        .card(card)
        .buttons(vec![Button::primary(
            format!("password:again:{length}:{count}"),
            "🔄 New passwords",
        )])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let length = ctx.arg_i64("length").unwrap_or(16);
        if !(8..=64).contains(&length) {
            ctx.reply_private(MessagePayload::new().card(error_card(
                "Invalid length",
                "Password length must be between 8 and 64 characters.",
            )))
            .await?;
            return Ok(());
        }
        let count = ctx.arg_i64("count").unwrap_or(1).clamp(1, 5) as usize;
        ctx.reply_private(payload(length as usize, count)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    if parts.get(1).copied() == Some("again") {
        let length = parts
            .get(2)
            .and_then(|p| p.parse::<i64>().ok())
            .unwrap_or(16)
            .clamp(8, 64) as usize;
        let count = parts
            .get(3)
            .and_then(|p| p.parse::<usize>().ok())
            .unwrap_or(1)
            .clamp(1, 5);
        ctx.reply_private(payload(length, count)).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::generate;

    #[test]
    fn generates_requested_length_with_all_classes() {
        for len in [8, 16, 32, 64] {
            let pwd = generate(len);
            assert_eq!(pwd.chars().count(), len);
            assert!(pwd.chars().any(|c| c.is_ascii_lowercase()));
            assert!(pwd.chars().any(|c| c.is_ascii_uppercase()));
            assert!(pwd.chars().any(|c| c.is_ascii_digit()));
            assert!(pwd.chars().any(|c| !c.is_ascii_alphanumeric()));
        }
    }
}
