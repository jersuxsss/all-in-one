use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, TEAL, error_card};
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;
use uuid::Uuid;

const FORMATS: &[&str] = &["standard", "compact", "braces", "upper"];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "uuid",
        about: "Generate one or more random UUID v4 identifiers",
        usage: "/uuid [count:<1-10>] [format:<standard|compact|braces|upper>]",
        example: "/uuid count:3 format:upper",
        category: Category::Tools,
        options: vec![
            CommandOptionDef::number(
                "count",
                "How many UUIDs to generate (1-10, default 1)",
                false,
            ),
            CommandOptionDef::text(
                "format",
                "Output format: standard, compact, braces or upper",
                false,
            )
            .with_choices(FORMATS),
        ],
        handler,
    }
}

fn format_uuid(id: Uuid, format: &str) -> String {
    match format {
        "compact" => id.simple().to_string(),
        "braces" => id.braced().to_string(),
        "upper" => id.hyphenated().to_string().to_uppercase(),
        _ => id.hyphenated().to_string(),
    }
}

fn payload(count: usize, format: &str) -> MessagePayload {
    let format = if FORMATS.contains(&format) {
        format
    } else {
        "standard"
    };
    let mut card = Card::new("🆔 UUID Generator")
        .text(format!(
            "Generated {} UUID v4 identifier{}.",
            count,
            if count == 1 { "" } else { "s" }
        ))
        .color(TEAL);
    for i in 1..=count {
        card = card.field(format!("UUID {i}"), format_uuid(Uuid::new_v4(), format));
    }
    card = card
        .field("Version", "4 (random)")
        .field("Format", format)
        .field("Count", count.to_string())
        .footer("All In One · uuid");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("uuid:again:{count}:{format}"), "🔄 New UUIDs"),
        Button::action("help:page:1", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let count = ctx.arg_i64("count").unwrap_or(1).clamp(1, 10) as usize;
        let format = ctx
            .arg_str("format")
            .map(|f| f.to_lowercase())
            .unwrap_or_else(|| "standard".to_string());
        if !FORMATS.contains(&format.as_str()) {
            ctx.reply(
                MessagePayload::new().card(
                    error_card(
                        "Unknown UUID format",
                        format!("\"{format}\" is not a supported format."),
                    )
                    .field("Formats", FORMATS.join(", ")),
                ),
            )
            .await?;
            return Ok(());
        }
        ctx.reply(payload(count, &format)).await?;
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
        let format = parts.get(3).copied().unwrap_or("standard");
        ctx.update(payload(count, format)).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::format_uuid;
    use uuid::Uuid;

    #[test]
    fn formats_uuid_variants() {
        let id = Uuid::parse_str("550e8400-e29b-41d4-a716-446655440000").unwrap();
        assert_eq!(
            format_uuid(id, "standard"),
            "550e8400-e29b-41d4-a716-446655440000"
        );
        assert_eq!(
            format_uuid(id, "compact"),
            "550e8400e29b41d4a716446655440000"
        );
        assert_eq!(
            format_uuid(id, "braces"),
            "{550e8400-e29b-41d4-a716-446655440000}"
        );
        assert_eq!(
            format_uuid(id, "upper"),
            "550E8400-E29B-41D4-A716-446655440000"
        );
    }
}
