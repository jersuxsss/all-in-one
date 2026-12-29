use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, PURPLE, error_card};
use crate::util::truncate;
use anyhow::Result;
use rand::seq::IndexedRandom;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "choose",
        about: "Let All In One pick one option for you",
        usage: "/choose options:<a, b, c>",
        example: "/choose options:Pizza, Sushi, Tacos",
        category: Category::QuickFun,
        options: vec![CommandOptionDef::text(
            "options",
            "Choices separated by commas (2-20)",
            true,
        )],
        handler,
    }
}

fn parse_options(raw: &str) -> Vec<String> {
    let mut options: Vec<String> = Vec::new();
    for part in raw.split([',', '|', ';', '\n']) {
        let cleaned = part.trim();
        if !cleaned.is_empty() && !options.iter().any(|o| o.eq_ignore_ascii_case(cleaned)) {
            options.push(cleaned.to_string());
        }
        if options.len() >= 20 {
            break;
        }
    }
    options
}

fn payload(options: &[String]) -> MessagePayload {
    let picked_idx = {
        let mut rng = rand::rng();
        options
            .choose(&mut rng)
            .map(|picked| options.iter().position(|o| o == picked).unwrap_or(0))
            .unwrap_or(0)
    };
    let picked = options.get(picked_idx).cloned().unwrap_or_default();
    let others: Vec<&String> = options
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != picked_idx)
        .map(|(_, o)| o)
        .collect();
    let runner_up = if others.is_empty() {
        None
    } else {
        let mut rng = rand::rng();
        others.choose(&mut rng).map(|s| (*s).clone())
    };
    let mut card = Card::new("🎯 Choose")
        .text(format!("I choose: {picked}"))
        .color(PURPLE)
        .field("Options", truncate(&options.join(" · "), 400))
        .field("Picked", &picked)
        .field("Options count", options.len().to_string())
        .field(
            "Odds",
            format!(
                "1 in {} ({:.0}%)",
                options.len(),
                100.0 / options.len() as f64
            ),
        );
    if let Some(runner_up) = runner_up {
        card = card.field("Runner-up", runner_up);
    }
    card = card.footer("All In One · choose");
    let joined = options.join("|");
    let mut buttons = vec![Button::action("help:page:3", "ℹ️ Help")];
    if joined.chars().count() <= 80 {
        buttons.insert(
            0,
            Button::primary(format!("choose:again:{joined}"), "🎯 Pick again"),
        );
    }
    MessagePayload::new().card(card).buttons(buttons)
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let raw = ctx.arg_str("options").unwrap_or_default();
        let options = parse_options(&raw);
        if options.len() < 2 {
            ctx.reply(MessagePayload::new().card(error_card(
                "I need at least two options",
                "Try /choose options:Pizza, Sushi, Tacos",
            )))
            .await?;
            return Ok(());
        }
        ctx.reply(payload(&options)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(3, ':').collect();
    if parts.get(1).copied() == Some("again") {
        let raw = parts.get(2).copied().unwrap_or("");
        let options = parse_options(raw);
        if options.len() >= 2 {
            ctx.update(payload(&options)).await?;
        }
    }
    Ok(())
}
