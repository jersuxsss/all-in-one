use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, TEAL};
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;
use uuid::Uuid;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "uuid",
        about: "Generate one or more random UUID v4 identifiers",
        usage: "/uuid [count:<1-10>]",
        example: "/uuid count:3",
        category: Category::Tools,
        options: vec![CommandOptionDef::number(
            "count",
            "How many UUIDs to generate (1-10, default 1)",
            false,
        )],
        handler,
    }
}

fn payload(count: usize) -> MessagePayload {
    let mut card = Card::new("🆔 UUID Generator")
        .text(format!(
            "Generated {} UUID v4 identifier{}.",
            count,
            if count == 1 { "" } else { "s" }
        ))
        .color(TEAL);
    for i in 1..=count {
        card = card.field(format!("UUID {i}"), Uuid::new_v4().to_string());
    }
    card = card.footer("All In One · uuid");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("uuid:again:{count}"), "🔄 New UUIDs"),
        Button::action("help:page:1", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let count = ctx.arg_i64("count").unwrap_or(1).clamp(1, 10) as usize;
        ctx.reply(payload(count)).await?;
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
