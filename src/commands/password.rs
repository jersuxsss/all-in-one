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
        usage: "/password [length:<16>] [count:<1-5>] [symbols:<yes|no>]",
        example: "/password length:20 count:3 symbols:yes",
        category: Category::Tools,
        options: vec![
            CommandOptionDef::number("length", "Password length, 8-64 (default 16)", false),
            CommandOptionDef::number("count", "How many passwords, 1-5 (default 1)", false),
            CommandOptionDef::text("symbols", "Include symbols: yes or no (default yes)", false)
                .with_choices(&["yes", "no"]),
        ],
        handler,
    }
}

fn generate(length: usize, symbols: bool) -> String {
    let mut rng = rand::rng();
    let mut chars: Vec<char> = Vec::with_capacity(length);
    chars.push(LOWER[rng.random_range(0..LOWER.len())] as char);
    chars.push(UPPER[rng.random_range(0..UPPER.len())] as char);
    chars.push(DIGITS[rng.random_range(0..DIGITS.len())] as char);
    let mut all: Vec<u8> = LOWER
        .iter()
        .chain(UPPER.iter())
        .chain(DIGITS.iter())
        .copied()
        .collect();
    if symbols {
        chars.push(SYMBOLS[rng.random_range(0..SYMBOLS.len())] as char);
        all.extend_from_slice(SYMBOLS);
    }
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

fn alphabet_size(symbols: bool) -> usize {
    LOWER.len() + UPPER.len() + DIGITS.len() + if symbols { SYMBOLS.len() } else { 0 }
}

fn entropy_bits(length: usize, symbols: bool) -> f64 {
    length as f64 * (alphabet_size(symbols) as f64).log2()
}

fn payload(length: usize, count: usize, symbols: bool) -> MessagePayload {
    let mut card = Card::new("🔑 Password Generator")
        .text("Keep these somewhere safe — only you can see this message.")
        .color(TEAL);
    for i in 1..=count {
        card = card.field(format!("Password {i}"), generate(length, symbols));
    }
    card = card
        .field("Length", length.to_string())
        .field("Strength", strength(length))
        .field("Symbols", if symbols { "Included" } else { "Excluded" })
        .field("Alphabet", format!("{} characters", alphabet_size(symbols)))
        .field(
            "Entropy",
            format!("{:.1} bits", entropy_bits(length, symbols)),
        )
        .footer("All In One · password generator");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(
            format!(
                "password:again:{length}:{count}:{}",
                if symbols { "yes" } else { "no" }
            ),
            "🔄 New passwords",
        ),
        Button::action("help:page:1", "ℹ️ Help"),
    ])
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
        let symbols = ctx
            .arg_str("symbols")
            .map(|s| !matches!(s.to_lowercase().as_str(), "no" | "false" | "off" | "0"))
            .unwrap_or(true);
        ctx.reply_private(payload(length as usize, count, symbols))
            .await?;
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
        let symbols = parts
            .get(4)
            .map(|p| !matches!(*p, "no" | "false" | "off" | "0"))
            .unwrap_or(true);
        ctx.reply_private(payload(length, count, symbols)).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{entropy_bits, generate};

    #[test]
    fn generates_requested_length_with_all_classes() {
        for len in [8, 16, 32, 64] {
            let pwd = generate(len, true);
            assert_eq!(pwd.chars().count(), len);
            assert!(pwd.chars().any(|c| c.is_ascii_lowercase()));
            assert!(pwd.chars().any(|c| c.is_ascii_uppercase()));
            assert!(pwd.chars().any(|c| c.is_ascii_digit()));
            assert!(pwd.chars().any(|c| !c.is_ascii_alphanumeric()));
        }
    }

    #[test]
    fn omits_symbols_when_disabled() {
        let pwd = generate(32, false);
        assert_eq!(pwd.chars().count(), 32);
        assert!(pwd.chars().all(|c| c.is_ascii_alphanumeric()));
        assert!(entropy_bits(16, true) > entropy_bits(16, false));
    }
}
