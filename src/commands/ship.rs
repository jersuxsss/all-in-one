use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::image::render_ship;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::MessagePayload;
use crate::util::truncate;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "ship",
        about: "Calculate the compatibility between two names",
        usage: "/ship first:<name> second:<name>",
        example: "/ship first:Iker second:Matador",
        category: Category::QuickFun,
        options: vec![
            CommandOptionDef::text("first", "First name", true),
            CommandOptionDef::text("second", "Second name", true),
        ],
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

fn score_for(first: &str, second: &str) -> u64 {
    let mut names = [first.trim().to_lowercase(), second.trim().to_lowercase()];
    names.sort();
    let key = format!("{}💘{}", names[0], names[1]);
    stable_hash(&key) % 101
}

fn verdict(score: u64) -> (&'static str, &'static str) {
    match score {
        0..=19 => ("Not meant to be", "#ff6a4d"),
        20..=39 => ("Just friends", "#8b95a3"),
        40..=59 => ("There's potential", "#ffb21e"),
        60..=79 => ("Great match", "#fc2673"),
        _ => ("Soulmates", "#4fae4d"),
    }
}

fn meter(score: u64) -> String {
    let filled = (score / 10).min(10) as usize;
    format!("{}{}", "█".repeat(filled), "░".repeat(10 - filled))
}

fn ship_name(first: &str, second: &str) -> String {
    let a: String = first
        .trim()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .take(3)
        .collect();
    let b: String = {
        let cleaned: Vec<char> = second
            .trim()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
        let start = cleaned.len().saturating_sub(3);
        cleaned[start..].iter().collect()
    };
    let combined = format!("{a}{b}");
    if combined.is_empty() {
        "—".to_string()
    } else {
        let mut chars = combined.chars();
        match chars.next() {
            Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str().to_lowercase()),
            None => "—".to_string(),
        }
    }
}

fn vibe(score: u64) -> &'static str {
    match score {
        0..=19 => "Opposites attract — or maybe not.",
        20..=39 => "A slow burn that could grow.",
        40..=59 => "There's a spark worth exploring.",
        60..=79 => "A strong match with great chemistry.",
        _ => "A match made in heaven!",
    }
}

fn build(first: &str, second: &str) -> (MessagePayload, Vec<u8>) {
    let score = score_for(first, second);
    let (label, color) = verdict(score);
    let card = Card::new("💘 Ship Calculator")
        .text(format!(
            "{} + {}",
            truncate(first, 40),
            truncate(second, 40)
        ))
        .color(color)
        .field("Score", format!("{score}%"))
        .field("Meter", meter(score))
        .field("Verdict", label)
        .field("Vibe", vibe(score))
        .field("Ship name", ship_name(first, second))
        .field(
            "Pair",
            format!("{} + {}", truncate(first, 40), truncate(second, 40)),
        )
        .footer("All In One · ship");
    let mut buttons = vec![Button::action("help:page:3", "ℹ️ Help")];
    let pair = format!("{first}|{second}");
    if pair.chars().count() <= 80 && !first.contains('|') && !second.contains('|') {
        buttons.insert(
            0,
            Button::primary(format!("ship:again:{pair}"), "🔁 Ship again"),
        );
    }
    let png = render_ship(first, second, score, label);
    (MessagePayload::new().card(card).buttons(buttons), png)
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let first = ctx.arg_str("first").unwrap_or_else(|| "You".to_string());
        let second = ctx.arg_str("second").unwrap_or_else(|| "Me".to_string());
        let (payload, png) = build(&first, &second);
        ctx.reply_with_image(payload, "ship.png", png).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(3, ':').collect();
    if parts.get(1).copied() == Some("again") {
        let raw = parts.get(2).copied().unwrap_or("");
        if let Some((first, second)) = raw.split_once('|') {
            let (payload, png) = build(first, second);
            ctx.update_with_image(payload, "ship.png", png).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{meter, score_for, ship_name};

    #[test]
    fn score_is_deterministic_and_order_independent() {
        let a = score_for("Iker", "Matador");
        let b = score_for("Matador", "Iker");
        assert_eq!(a, b);
        assert!(a <= 100);
        assert_eq!(a, score_for("iker", "matador"));
    }

    #[test]
    fn builds_meter_and_ship_name() {
        assert_eq!(meter(0), "░░░░░░░░░░");
        assert_eq!(meter(100), "██████████");
        assert_eq!(meter(50), "█████░░░░░");
        assert_eq!(ship_name("Iker", "Matador"), "Ikedor");
    }
}
