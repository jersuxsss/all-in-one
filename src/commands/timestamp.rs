use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{BLUE, MessagePayload, error_card};
use crate::util::{format_duration, human_time};
use anyhow::Result;
use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, TimeZone, Utc};
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "timestamp",
        about: "Convert between Unix timestamps and human dates",
        usage: "/timestamp value:<1700000000|2027-01-01>",
        example: "/timestamp value:2027-01-01",
        category: Category::Tools,
        options: vec![CommandOptionDef::text(
            "value",
            "Unix seconds/milliseconds or a date like 2027-01-01 or 2027-01-01 15:30",
            true,
        )],
        handler,
    }
}

fn parse_input(input: &str) -> Result<(DateTime<Utc>, &'static str), String> {
    let s = input.trim();
    if s.is_empty() {
        return Err("Give me a Unix timestamp or a date like 2027-01-01.".to_string());
    }
    if s.chars().all(|c| c.is_ascii_digit()) {
        let n: i64 = s
            .parse()
            .map_err(|_| "That number is too large.".to_string())?;
        let (secs, millis, kind) = if s.len() >= 13 {
            (n / 1000, n, "milliseconds")
        } else {
            (n, n * 1000, "seconds")
        };
        let nanos = ((millis % 1000).abs() * 1_000_000) as u32;
        let dt = DateTime::from_timestamp(secs, nanos)
            .ok_or_else(|| "That timestamp is out of range.".to_string())?;
        return Ok((dt, kind));
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Ok((dt.with_timezone(&Utc), "ISO 8601"));
    }
    for fmt in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M:%S"] {
        if let Ok(ndt) = NaiveDateTime::parse_from_str(s, fmt) {
            return Ok((Utc.from_utc_datetime(&ndt), "date"));
        }
    }
    if let Ok(nd) = NaiveDate::parse_from_str(s, "%Y-%m-%d")
        && let Some(ndt) = nd.and_hms_opt(0, 0, 0)
    {
        return Ok((Utc.from_utc_datetime(&ndt), "date"));
    }
    Err("I couldn't read that. Use Unix seconds/milliseconds or YYYY-MM-DD [HH:MM].".to_string())
}

fn relative(dt: DateTime<Utc>) -> String {
    let diff = dt.timestamp() - Utc::now().timestamp();
    if diff == 0 {
        "now".to_string()
    } else if diff > 0 {
        format!("in {}", format_duration(diff))
    } else {
        format!("{} ago", format_duration(-diff))
    }
}

fn build_payload(input: &str) -> MessagePayload {
    let buttons = vec![
        Button::action("timestamp:now", "🕒 Now"),
        Button::action("timestamp:random", "🎲 Random"),
        Button::action("help:page:1", "ℹ️ Help"),
    ];
    match parse_input(input) {
        Ok((dt, kind)) => {
            let card = Card::new("🕰️ Timestamp Converter")
                .text(format!("{input} → {}", human_time(dt)))
                .color(BLUE)
                .field("Unix seconds", dt.timestamp().to_string())
                .field("Unix milliseconds", dt.timestamp_millis().to_string())
                .field("ISO 8601", dt.format("%Y-%m-%dT%H:%M:%SZ").to_string())
                .field(
                    "Date (UTC)",
                    dt.format("%A, %d %B %Y · %H:%M:%S UTC").to_string(),
                )
                .field("Weekday", dt.format("%A").to_string())
                .field("Day of year", dt.ordinal().to_string())
                .field(
                    "ISO week",
                    format!("{}-W{:02}", dt.iso_week().year(), dt.iso_week().week()),
                )
                .field("Relative", relative(dt))
                .field("Input type", kind)
                .footer("All In One · timestamp converter");
            MessagePayload::new().card(card).buttons(buttons)
        }
        Err(msg) => {
            let card = error_card("🕰️ Timestamp Converter", msg).field(
                "Examples",
                "1700000000 · 1700000000000 · 2027-01-01 · 2027-01-01 15:30",
            );
            MessagePayload::new().card(card).buttons(buttons)
        }
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let input = ctx.arg_str("value").unwrap_or_default();
        ctx.reply(build_payload(&input)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    match ctx.interaction.name.as_str() {
        "timestamp:now" => {
            let now = Utc::now().timestamp().to_string();
            ctx.update(build_payload(&now)).await?;
        }
        "timestamp:random" => {
            let secs = {
                let mut rng = rand::rng();
                rng.random_range(946_684_800i64..2_049_513_600i64)
            };
            ctx.update(build_payload(&secs.to_string())).await?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse_input;

    #[test]
    fn parses_unix_and_dates() {
        let (dt, kind) = parse_input("1700000000").unwrap();
        assert_eq!(kind, "seconds");
        assert_eq!(dt.timestamp(), 1700000000);
        let (dt, kind) = parse_input("1700000000000").unwrap();
        assert_eq!(kind, "milliseconds");
        assert_eq!(dt.timestamp(), 1700000000);
        let (dt, _) = parse_input("2027-01-01").unwrap();
        assert_eq!(dt.format("%Y-%m-%d").to_string(), "2027-01-01");
        let (dt, _) = parse_input("2027-01-01 15:30").unwrap();
        assert_eq!(dt.format("%H:%M").to_string(), "15:30");
        assert!(parse_input("not a date").is_err());
    }
}
