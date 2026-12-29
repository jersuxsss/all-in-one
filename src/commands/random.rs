use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, TEAL, error_card};
use anyhow::Result;
use rand::RngExt;
use rand::seq::index::sample;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "random",
        about: "Generate random numbers in a range",
        usage: "/random [min:<1>] [max:<100>] [count:<1-10>] [unique:<yes|no>]",
        example: "/random min:1 max:100 count:5 unique:yes",
        category: Category::Tools,
        options: vec![
            CommandOptionDef::number("min", "Minimum value (default 1)", false),
            CommandOptionDef::number("max", "Maximum value (default 100)", false),
            CommandOptionDef::number("count", "How many numbers, 1-10 (default 1)", false),
            CommandOptionDef::text(
                "unique",
                "Avoid repeating numbers: yes or no (default no)",
                false,
            )
            .with_choices(&["yes", "no"]),
        ],
        handler,
    }
}

fn generate_numbers(min: i64, max: i64, count: usize, unique: bool) -> Vec<i64> {
    let mut rng = rand::rng();
    if unique && count > 1 {
        let span = (max as i128 - min as i128 + 1) as usize;
        if count <= span {
            let picks = sample(&mut rng, span, count);
            return picks
                .into_iter()
                .map(|offset| min + offset as i64)
                .collect();
        }
    }
    (0..count).map(|_| rng.random_range(min..=max)).collect()
}

fn payload(min: i64, max: i64, count: usize, unique: bool) -> MessagePayload {
    let numbers = generate_numbers(min, max, count, unique);
    let sum: i64 = numbers.iter().sum();
    let mut card = Card::new("🎲 Random Number")
        .text(format!(
            "{} number{} between {} and {}{}.",
            count,
            if count == 1 { "" } else { "s" },
            min,
            max,
            if unique { " (unique)" } else { "" }
        ))
        .color(TEAL);
    if count == 1 {
        card = card.field("Result", numbers[0].to_string());
    } else {
        let lowest = numbers.iter().min().copied().unwrap_or(min);
        let highest = numbers.iter().max().copied().unwrap_or(max);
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
            )
            .field("Lowest", lowest.to_string())
            .field("Highest", highest.to_string());
    }
    card = card
        .field("Range", format!("{min} to {max}"))
        .field("Unique", if unique { "Yes" } else { "No" })
        .footer("All In One · random");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(
            format!(
                "random:again:{min}:{max}:{count}:{}",
                if unique { "yes" } else { "no" }
            ),
            "🎲 Roll again",
        ),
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
        let unique = ctx
            .arg_str("unique")
            .map(|s| matches!(s.to_lowercase().as_str(), "yes" | "true" | "on" | "1"))
            .unwrap_or(false);
        if unique && count > 1 {
            let span = (max as i128 - min as i128 + 1) as usize;
            if count > span {
                ctx.reply(MessagePayload::new().card(error_card(
                    "Not enough unique numbers",
                    format!(
                        "The range {min}..{max} only has {span} value{} but you asked for {count}.",
                        if span == 1 { "" } else { "s" }
                    ),
                )))
                .await?;
                return Ok(());
            }
        }
        ctx.reply(payload(min, max, count, unique)).await?;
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
        let unique = parts
            .get(5)
            .map(|p| matches!(*p, "yes" | "true" | "on" | "1"))
            .unwrap_or(false);
        if min <= max && (max as i128 - min as i128) <= 1_000_000_000_000 {
            let span = (max as i128 - min as i128 + 1) as usize;
            if !unique || count == 1 || count <= span {
                ctx.update(payload(min, max, count, unique)).await?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::generate_numbers;

    #[test]
    fn generates_requested_count_in_range() {
        let numbers = generate_numbers(1, 10, 5, false);
        assert_eq!(numbers.len(), 5);
        assert!(numbers.iter().all(|n| (1..=10).contains(n)));
    }

    #[test]
    fn generates_unique_numbers() {
        let numbers = generate_numbers(1, 100, 10, true);
        assert_eq!(numbers.len(), 10);
        let mut sorted = numbers.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 10);
        assert!(numbers.iter().all(|n| (1..=100).contains(n)));
    }
}
