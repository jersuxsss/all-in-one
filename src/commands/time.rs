use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{BLUE, MessagePayload, error_card};
use anyhow::Result;
use chrono::{Datelike, Utc};
use chrono_tz::Tz;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

const COMMON_ZONES: &[&str] = &[
    "UTC",
    "Europe/Madrid",
    "Europe/London",
    "America/New_York",
    "America/Los_Angeles",
    "Asia/Tokyo",
    "Australia/Sydney",
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "time",
        about: "Show the current time in any timezone",
        usage: "/time [zone:<Europe/Madrid>]",
        example: "/time zone:Asia/Tokyo",
        category: Category::Tools,
        options: vec![
            CommandOptionDef::text(
                "zone",
                "IANA timezone, e.g. Europe/Madrid, America/New_York, Asia/Tokyo",
                false,
            )
            .with_choices(COMMON_ZONES),
        ],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let zone = ctx.arg_str("zone");
        let payload = build_payload(zone.as_deref());
        ctx.reply(payload).await?;
        Ok(())
    })
}

fn build_payload(zone: Option<&str>) -> MessagePayload {
    let now = Utc::now();
    match zone {
        None => {
            let mut card = Card::new("🕒 World Clock")
                .text("Current time around the world.")
                .color(BLUE);
            for name in COMMON_ZONES {
                if let Ok(tz) = name.parse::<Tz>() {
                    let local = now.with_timezone(&tz);
                    card = card.field(
                        *name,
                        format!("{} · {}", local.format("%H:%M"), local.format("%a %d %b")),
                    );
                }
            }
            card = card.footer("All In One · world clock · pass zone:<name> for details");
            MessagePayload::new().card(card).buttons(vec![
                Button::action("time:refresh", "🔄 Refresh"),
                Button::action("time:random", "🎲 Random zone"),
                Button::action("help:page:1", "ℹ️ Help"),
            ])
        }
        Some(name) => match name.parse::<Tz>() {
            Ok(tz) => {
                let local = now.with_timezone(&tz);
                let card = Card::new(format!("🕒 {name}"))
                    .text(format!("Current time in {name}."))
                    .color(BLUE)
                    .field("Time", local.format("%H:%M:%S").to_string())
                    .field("Date", local.format("%A, %d %B %Y").to_string())
                    .field("UTC offset", local.format("%:z").to_string())
                    .field("UTC time", now.format("%H:%M:%S UTC").to_string())
                    .field("Day of year", local.ordinal().to_string())
                    .field("ISO week", format!("{}-W{:02}", local.iso_week().year(), local.iso_week().week()))
                    .field("Unix timestamp", local.timestamp().to_string())
                    .field("Timezone", name)
                    .footer("All In One · world clock");
                MessagePayload::new().card(card).buttons(vec![
                    Button::action(format!("time:refresh:{name}"), "🔄 Refresh"),
                    Button::action("time:refresh", "🌍 World clock"),
                    Button::action("time:random", "🎲 Random zone"),
                    Button::action("help:page:1", "ℹ️ Help"),
                ])
            }
            Err(_) => MessagePayload::new().card(
                error_card(
                    "Unknown timezone",
                    format!("\"{name}\" isn't a valid IANA timezone."),
                )
                .field(
                    "Examples",
                    "UTC, Europe/Madrid, Europe/London, America/New_York, America/Los_Angeles, Asia/Tokyo, Australia/Sydney",
                ),
            ),
        },
    }
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    match parts.get(1).copied().unwrap_or("") {
        "refresh" => {
            let zone = parts.get(2).copied();
            ctx.update(build_payload(zone)).await?;
        }
        "random" => {
            let zone = {
                let mut rng = rand::rng();
                COMMON_ZONES[rng.random_range(0..COMMON_ZONES.len())]
            };
            ctx.update(build_payload(Some(zone))).await?;
        }
        _ => {}
    }
    Ok(())
}
