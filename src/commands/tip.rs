use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{GREEN, MessagePayload, error_card};
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "tip",
        about: "Split a bill and calculate the tip per person",
        usage: "/tip bill:<amount> [percent:<10>] [people:<1>]",
        example: "/tip bill:50 percent:10 people:2",
        category: Category::Tools,
        options: vec![
            CommandOptionDef::number("bill", "Bill amount", true),
            CommandOptionDef::number("percent", "Tip percentage (default 10)", false),
            CommandOptionDef::number(
                "people",
                "How many people split the bill (default 1)",
                false,
            ),
        ],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let Some(bill) = ctx.arg_f64("bill") else {
            ctx.reply(MessagePayload::new().card(error_card(
                "What's the bill?",
                "Try /tip bill:50 percent:10 people:2",
            )))
            .await?;
            return Ok(());
        };
        let percent = ctx.arg_f64("percent").unwrap_or(10.0);
        let people = ctx.arg_i64("people").unwrap_or(1);
        if !(0.0..=1_000_000_000.0).contains(&bill) || bill <= 0.0 {
            ctx.reply(MessagePayload::new().card(error_card(
                "That bill looks off",
                "Use a positive amount, like /tip bill:50",
            )))
            .await?;
            return Ok(());
        }
        if !(0.0..=100.0).contains(&percent) {
            ctx.reply(MessagePayload::new().card(error_card(
                "Tip percentage must be 0-100",
                "Try /tip bill:50 percent:10",
            )))
            .await?;
            return Ok(());
        }
        if !(1..=50).contains(&people) {
            ctx.reply(MessagePayload::new().card(error_card(
                "People must be between 1 and 50",
                "Try /tip bill:50 people:2",
            )))
            .await?;
            return Ok(());
        }
        let tip = bill * percent / 100.0;
        let total = bill + tip;
        let per_person = total / people as f64;
        let card = Card::new("💵 Tip Calculator")
            .text(format!(
                "Tip: {:.2} · Total: {:.2} · {:.2} per person",
                tip, total, per_person
            ))
            .color(GREEN)
            .field("Bill", format!("{bill:.2}"))
            .field("Tip", format!("{percent:.1}%"))
            .field("Tip amount", format!("{tip:.2}"))
            .field("Total", format!("{total:.2}"))
            .field("People", people.to_string())
            .field("Per person", format!("{per_person:.2}"))
            .footer("All In One · tip calculator");
        ctx.reply(
            MessagePayload::new()
                .card(card)
                .buttons(vec![Button::action("help:page:1", "ℹ️ Help")]),
        )
        .await?;
        Ok(())
    })
}
