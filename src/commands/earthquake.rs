use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, RED, error_card};
use crate::util::{format_duration, truncate};
use anyhow::Result;
use chrono::Utc;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "earthquake",
        about: "See the strongest recent earthquakes from around the world",
        usage: "/earthquake [period:<day|week>]",
        example: "/earthquake period:day",
        category: Category::Lookups,
        options: vec![
            CommandOptionDef::text("period", "Time window: day or week (default day)", false)
                .with_choices(&["day", "week"]),
        ],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let period = ctx
            .arg_str("period")
            .unwrap_or_else(|| "day".to_string())
            .to_lowercase();
        let (url, label) = if period == "week" {
            (
                "https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/all_week.geojson",
                "past week",
            )
        } else {
            (
                "https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/all_day.geojson",
                "past day",
            )
        };
        let response = ctx.bot.http.get(url).send().await;
        let response = match response {
            Ok(r) => r,
            Err(err) => {
                ctx.reply(MessagePayload::new().card(error_card(
                    "Earthquake lookup failed",
                    format!("Could not reach USGS: {err}"),
                )))
                .await?;
                return Ok(());
            }
        };
        let data: Value = response.json().await.unwrap_or(Value::Null);
        let features = data
            .get("features")
            .and_then(|f| f.as_array())
            .cloned()
            .unwrap_or_default();
        if features.is_empty() {
            ctx.reply(MessagePayload::new().card(error_card(
                "No earthquakes reported",
                "USGS has no events for that period right now.",
            )))
            .await?;
            return Ok(());
        }
        let now_ms = Utc::now().timestamp_millis();
        let mut quakes: Vec<(f64, String, i64, f64, String, bool)> = Vec::new();
        for feature in &features {
            let props = feature.get("properties").cloned().unwrap_or(Value::Null);
            let mag = props.get("mag").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let place = props
                .get("place")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown location")
                .to_string();
            let time = props.get("time").and_then(|v| v.as_i64()).unwrap_or(0);
            let url = props
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let tsunami = props.get("tsunami").and_then(|v| v.as_i64()).unwrap_or(0) == 1;
            let depth = feature
                .get("geometry")
                .and_then(|g| g.get("coordinates"))
                .and_then(|c| c.as_array())
                .and_then(|a| a.get(2))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            quakes.push((mag, place, time, depth, url, tsunami));
        }
        quakes.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        quakes.truncate(5);
        let strongest_url = quakes.first().map(|q| q.4.clone()).unwrap_or_default();
        let mut card = Card::new(format!("🌋 Earthquakes · {label}"))
            .text(format!(
                "{} earthquakes recorded in the {label}. Strongest:",
                features.len()
            ))
            .color(RED);
        for (mag, place, time, depth, _, tsunami) in &quakes {
            let age = ((now_ms - *time) / 1000).max(0);
            let mut value = format!("{} ago · depth {:.0} km", format_duration(age), depth);
            if *tsunami {
                value.push_str(" · 🌊 tsunami alert");
            }
            card = card.field(format!("M {:.1} · {}", mag, truncate(place, 48)), value);
        }
        card = card.footer("USGS · All In One");
        let mut buttons = vec![Button::action("help:page:6", "ℹ️ Help")];
        if !strongest_url.is_empty() {
            buttons.insert(0, Button::link("Strongest on USGS", strongest_url));
        }
        ctx.reply(MessagePayload::new().card(card).buttons(buttons))
            .await?;
        Ok(())
    })
}
