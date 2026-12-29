use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, PURPLE, error_card};
use crate::util::{format_duration, human_time};
use anyhow::Result;
use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "countdown",
        about: "Count down to a date and time",
        usage: "/countdown date:<2027-01-01> [name:<New Year>]",
        example: "/countdown date:2027-01-01 name:New Year",
        category: Category::Interactive,
        options: vec![
            CommandOptionDef::text(
                "date",
                "Target date: YYYY-MM-DD or YYYY-MM-DD HH:MM (UTC)",
                true,
            ),
            CommandOptionDef::text("name", "What are we counting down to?", false),
        ],
        handler,
    }
}

fn parse_target(input: &str) -> Result<DateTime<Utc>, String> {
    let s = input.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Ok(dt.with_timezone(&Utc));
    }
    for fmt in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M:%S"] {
        if let Ok(ndt) = NaiveDateTime::parse_from_str(s, fmt) {
            return Ok(Utc.from_utc_datetime(&ndt));
        }
    }
    if let Ok(nd) = NaiveDate::parse_from_str(s, "%Y-%m-%d")
        && let Some(ndt) = nd.and_hms_opt(0, 0, 0)
    {
        return Ok(Utc.from_utc_datetime(&ndt));
    }
    Err("I couldn't read that date. Use YYYY-MM-DD or YYYY-MM-DD HH:MM (UTC).".to_string())
}

fn build_payload(raw_date: &str, name: &str) -> MessagePayload {
    match parse_target(raw_date) {
        Ok(target) => {
            let now = Utc::now();
            let diff = target.timestamp() - now.timestamp();
            let mut buttons = vec![Button::action("help:page:2", "ℹ️ Help")];
            if raw_date.chars().count() + name.chars().count() <= 80 && !name.contains('|') {
                buttons.insert(
                    0,
                    Button::primary(format!("countdown:refresh:{raw_date}|{name}"), "🔄 Refresh"),
                );
            }
            if diff <= 0 {
                let card = error_card(
                    format!("⏳ {name}"),
                    format!("{} has already passed.", human_time(target)),
                )
                .field("Target", human_time(target))
                .field("Now", human_time(now))
                .field("Time since", format_duration(-diff))
                .field("Target weekday", target.format("%A").to_string())
                .footer("All In One · countdown");
                return MessagePayload::new().card(card).buttons(buttons);
            }
            let days = diff / 86_400;
            let hours = (diff % 86_400) / 3_600;
            let minutes = (diff % 3_600) / 60;
            let seconds = diff % 60;
            let card = Card::new(format!("⏳ {name}"))
                .text(format!(
                    "{} until {}.",
                    format_duration(diff),
                    human_time(target)
                ))
                .color(PURPLE)
                .field("Target date", human_time(target))
                .field("Target weekday", target.format("%A").to_string())
                .field("Time left", format_duration(diff))
                .field("Days", days.to_string())
                .field("Hours", hours.to_string())
                .field("Minutes", minutes.to_string())
                .field("Seconds", seconds.to_string())
                .field("Total hours", (diff / 3_600).to_string())
                .field("Total minutes", (diff / 60).to_string())
                .field("Total seconds", diff.to_string())
                .footer("All In One · countdown");
            MessagePayload::new().card(card).buttons(buttons)
        }
        Err(msg) => MessagePayload::new()
            .card(error_card("⏳ Countdown", msg).field(
                "Examples",
                "2027-01-01 · 2027-06-15 18:00 · 2027-12-31T23:59:59Z",
            ))
            .buttons(vec![Button::action("help:page:2", "ℹ️ Help")]),
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let raw_date = ctx.arg_str("date").unwrap_or_default();
        let name = ctx
            .arg_str("name")
            .unwrap_or_else(|| "Countdown".to_string());
        ctx.reply(build_payload(&raw_date, &name)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(3, ':').collect();
    if parts.get(1).copied() == Some("refresh") {
        let raw = parts.get(2).copied().unwrap_or("");
        let (date, name) = raw.split_once('|').unwrap_or((raw, "Countdown"));
        ctx.update(build_payload(date, name)).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse_target;

    #[test]
    fn parses_dates() {
        assert_eq!(
            parse_target("2027-01-01")
                .unwrap()
                .format("%Y-%m-%d")
                .to_string(),
            "2027-01-01"
        );
        assert_eq!(
            parse_target("2027-06-15 18:30")
                .unwrap()
                .format("%H:%M")
                .to_string(),
            "18:30"
        );
        assert!(parse_target("soon").is_err());
    }
}
