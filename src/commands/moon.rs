use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{BLUE, MessagePayload};
use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use std::f64::consts::PI;
use std::future::Future;
use std::pin::Pin;

const SYNODIC_MONTH: f64 = 29.530588853;
const REFERENCE_NEW_MOON: i64 = 947_182_440;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "moon",
        about: "See today's moon phase, illumination and next full moon",
        usage: "/moon",
        example: "/moon",
        category: Category::Tools,
        options: vec![],
        handler,
    }
}

pub fn moon_age(now: DateTime<Utc>) -> f64 {
    let days = (now.timestamp() - REFERENCE_NEW_MOON) as f64 / 86_400.0;
    days.rem_euclid(SYNODIC_MONTH)
}

pub fn phase_name(fraction: f64) -> (&'static str, &'static str) {
    let f = fraction.rem_euclid(1.0);
    if f < 0.03 || f >= 0.97 {
        ("🌑", "New Moon")
    } else if f < 0.22 {
        ("🌒", "Waxing Crescent")
    } else if f < 0.28 {
        ("🌓", "First Quarter")
    } else if f < 0.47 {
        ("🌔", "Waxing Gibbous")
    } else if f < 0.53 {
        ("🌕", "Full Moon")
    } else if f < 0.72 {
        ("🌖", "Waning Gibbous")
    } else if f < 0.78 {
        ("🌗", "Last Quarter")
    } else {
        ("🌘", "Waning Crescent")
    }
}

pub fn illumination(fraction: f64) -> f64 {
    (1.0 - (2.0 * PI * fraction).cos()) / 2.0 * 100.0
}

fn upcoming(now: DateTime<Utc>, fraction: f64, target: f64) -> (i64, String) {
    let days = ((target - fraction).rem_euclid(1.0) * SYNODIC_MONTH).round() as i64;
    let date = (now + Duration::days(days)).format("%b %-d").to_string();
    let text = if days == 0 {
        "Today".to_string()
    } else {
        format!("in {days} day{} · {date}", if days == 1 { "" } else { "s" })
    };
    (days, text)
}

fn build_payload(now: DateTime<Utc>) -> MessagePayload {
    let age = moon_age(now);
    let fraction = age / SYNODIC_MONTH;
    let (emoji, name) = phase_name(fraction);
    let lit = illumination(fraction);
    let (to_full, full_text) = upcoming(now, fraction, 0.5);
    let (to_new, new_text) = upcoming(now, fraction, 0.0);
    let (_, first_text) = upcoming(now, fraction, 0.25);
    let (_, last_text) = upcoming(now, fraction, 0.75);
    let card = Card::new("🌙 Moon Phase")
        .text(format!("{emoji} {name} · {lit:.0}% illuminated"))
        .color(BLUE)
        .field("Phase", format!("{emoji} {name}"))
        .field("Illumination", format!("{lit:.1}%"))
        .field("Moon age", format!("{age:.1} days"))
        .field("Cycle progress", format!("{:.0}%", fraction * 100.0))
        .field(
            "Days until full moon",
            if to_full == 0 {
                "Today".to_string()
            } else {
                to_full.to_string()
            },
        )
        .field(
            "Days until new moon",
            if to_new == 0 {
                "Today".to_string()
            } else {
                to_new.to_string()
            },
        )
        .field("Next full moon", full_text)
        .field("Next new moon", new_text)
        .field("Next first quarter", first_text)
        .field("Next last quarter", last_text)
        .footer("All In One · moon phase");
    MessagePayload::new().card(card).buttons(vec![
        Button::action("moon:refresh", "🔄 Refresh"),
        Button::action("help:page:1", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        ctx.reply(build_payload(Utc::now())).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    if ctx.interaction.name == "moon:refresh" {
        ctx.update(build_payload(Utc::now())).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_known_moon_phases() {
        let full = DateTime::from_timestamp(1_736_807_220, 0).unwrap();
        let age = moon_age(full);
        let fraction = age / SYNODIC_MONTH;
        assert_eq!(phase_name(fraction).1, "Full Moon");
        assert!(illumination(fraction) > 99.0);
        let new = DateTime::from_timestamp(1_738_154_160, 0).unwrap();
        let fraction = moon_age(new) / SYNODIC_MONTH;
        assert_eq!(phase_name(fraction).1, "New Moon");
        assert!(illumination(fraction) < 1.0);
    }
}
