use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, TEAL, error_card};
use anyhow::Result;
use rand::Rng;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "random",
        about: "Generate random numbers in a range",
        usage: "/random [min:<1>] [max:<100>] [count:<1-10>]",
        example: "/random min:1 max:100 count:5",
        category: Category::Tools,
        options: vec![
            CommandOptionDef::number("min", "Minimum value (default 1)", false),
            CommandOptionDef::number("max", "Maximum value (default 100)", false),
            CommandOptionDef::number("count", "How many numbers, 1-10 (default 1)", false),
        ],
        handler,
    }
}

fn payload(min: i64, max: i64, count: usize) -> MessagePayload {
    let numbers: Vec<i64> = {
        let mut rng = rand::thread_rng();
        (0..count).map(|_| rng.gen_range(min..=max)).collect()
    };
    let sum: i64 = numbers.iter().sum();
    let mut card = Card::new("🎲 Random Number")
        .text(format!(
            "{} number{} between {} and {}.",
            count,
            if count == 1 { "" } else { "s" },
            min,
            max
        ))
        .color(TEAL);
    if count == 1 {
        card = card.field("Result", numbers[0].to_string());
    } else {
        card = card
            .field(
                "Results",
                numbers
                    .iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
            )
            .field("Sum", sum.to_string())
            .field(
                "Average",
                crate::util::format_number(sum as f64 / count as f64),
            );
    }
    card = card
        .field("Range", format!("{min} to {max}"))
        .footer("All In One · random");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("random:again:{min}:{max}:{count}"), "🎲 Roll again"),
        Button::action("help:page:1", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let min = ctx.arg_i64("min").unwrap_or(1);
        let max = ctx.arg_i64("max").unwrap_or(100);
        if min > max {
            ctx.reply(MessagePayload::new().card(error_card(
                "Invalid range",
                format!("The minimum ({min}) is bigger than the maximum ({max})."),
            )))
            .await?;
            return Ok(());
        }
        if (max as i128 - min as i128) > 1_000_000_000_000 {
            ctx.reply(MessagePayload::new().card(error_card(
                "Range too large",
                "Keep the range under one trillion values.",
            )))
            .await?;
            return Ok(());
        }
        let count = ctx.arg_i64("count").unwrap_or(1).clamp(1, 10) as usize;
        ctx.reply(payload(min, max, count)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    if parts.get(1).copied() == Some("again") {
        let min = parts
            .get(2)
            .and_then(|p| p.parse::<i64>().ok())
            .unwrap_or(1);
        let max = parts
            .get(3)
            .and_then(|p| p.parse::<i64>().ok())
            .unwrap_or(100);
        let count = parts
            .get(4)
            .and_then(|p| p.parse::<usize>().ok())
            .unwrap_or(1)
            .clamp(1, 10);
        if min <= max && (max as i128 - min as i128) <= 1_000_000_000_000 {
            ctx.update(payload(min, max, count)).await?;
        }
    }
    Ok(())
}
