use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{AMBER, MessagePayload, error_card};
use anyhow::Result;
use rand::Rng;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "coinflip",
        about: "Flip one or more coins and see heads or tails",
        usage: "/coinflip [count:<1-10>]",
        example: "/coinflip count:3",
        category: Category::QuickFun,
        options: vec![CommandOptionDef::number(
            "count",
            "How many coins to flip, 1-10 (default 1)",
            false,
        )],
        handler,
    }
}

fn payload(count: usize) -> MessagePayload {
    let flips: Vec<bool> = {
        let mut rng = rand::thread_rng();
        (0..count).map(|_| rng.gen_bool(0.5)).collect()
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
    let card = Card::new("🪙 Coin Flip")
        .text(if count == 1 {
            results[0].clone()
        } else {
            format!("{count} coins flipped — {winner}")
        })
        .color(AMBER)
        .field("Results", results.join(" · "))
        .field("Heads", heads.to_string())
        .field("Tails", tails.to_string())
        .footer("All In One · coin flip");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("coinflip:again:{count}"), "🪙 Flip again"),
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
        ctx.reply(payload(count as usize)).await?;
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
        ctx.update(payload(count)).await?;
    }
    Ok(())
}
