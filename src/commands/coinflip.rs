use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{AMBER, MessagePayload, error_card};
use anyhow::Result;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "coinflip",
        about: "Flip one or more coins and see heads or tails",
        usage: "/coinflip [count:<1-10>] [call:<heads|tails>]",
        example: "/coinflip count:3 call:heads",
        category: Category::QuickFun,
        options: vec![
            CommandOptionDef::number("count", "How many coins to flip, 1-10 (default 1)", false),
            CommandOptionDef::text("call", "Call it: heads or tails (optional)", false)
                .with_choices(&["heads", "tails"]),
        ],
        handler,
    }
}

fn payload(count: usize, call: Option<&str>) -> MessagePayload {
    let flips: Vec<bool> = {
        let mut rng = rand::rng();
        (0..count).map(|_| rng.random_bool(0.5)).collect()
    };
    let heads = flips.iter().filter(|h| **h).count();
    let tails = count - heads;
    let results: Vec<String> = flips
        .iter()
        .map(|h| {
            if *h {
                "🪙 Heads".to_string()
            } else {
                "🪙 Tails".to_string()
            }
        })
        .collect();
    let winner = if heads > tails {
        "Heads wins!"
    } else if tails > heads {
        "Tails wins!"
    } else {
        "It's a tie!"
    };
    let call = call.map(|c| c.to_lowercase());
    let call_text = call.as_deref().map(|c| {
        let called_heads = c == "heads";
        let correct = if count == 1 {
            flips[0] == called_heads
        } else if heads == tails {
            false
        } else {
            (heads > tails) == called_heads
        };
        format!(
            "{} — {}",
            if called_heads { "Heads" } else { "Tails" },
            if correct { "correct! ✅" } else { "wrong ❌" }
        )
    });
    let mut card = Card::new("🪙 Coin Flip")
        .text(if count == 1 {
            results[0].clone()
        } else {
            format!("{count} coins flipped — {winner}")
        })
        .color(AMBER)
        .field("Results", results.join(" · "))
        .field(
            "Heads",
            format!("{} ({:.0}%)", heads, heads as f64 * 100.0 / count as f64),
        )
        .field(
            "Tails",
            format!("{} ({:.0}%)", tails, tails as f64 * 100.0 / count as f64),
        );
    if let Some(call_text) = call_text {
        card = card.field("Your call", call_text);
    }
    card = card.footer("All In One · coin flip");
    let call_arg = call.as_deref().unwrap_or("none");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(
            format!("coinflip:again:{count}:{call_arg}"),
            "🪙 Flip again",
        ),
        Button::action("help:page:3", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let count = ctx.arg_i64("count").unwrap_or(1);
        if !(1..=10).contains(&count) {
            ctx.reply(MessagePayload::new().card(error_card(
                "Invalid count",
                "Flip between 1 and 10 coins at a time.",
            )))
            .await?;
            return Ok(());
        }
        let call = ctx.arg_str("call");
        ctx.reply(payload(count as usize, call.as_deref())).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    if parts.get(1).copied() == Some("again") {
        let count = parts
            .get(2)
            .and_then(|p| p.parse::<usize>().ok())
            .unwrap_or(1)
            .clamp(1, 10);
        let call = parts
            .get(3)
            .copied()
            .filter(|c| matches!(*c, "heads" | "tails"));
        ctx.update(payload(count, call)).await?;
    }
    Ok(())
}
