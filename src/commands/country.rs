use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{BLUE, MessagePayload, error_card};
use crate::util::{format_int, truncate};
use anyhow::Result;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "country",
        about: "Look up a country: capital, currency, dial code and population",
        usage: "/country name:<Spain>",
        example: "/country name:Spain",
        category: Category::Lookups,
        options: vec![CommandOptionDef::text(
            "name",
            "Country name, e.g. Spain, Japan, Brazil",
            true,
        )],
        handler,
    }
}

pub fn flag_emoji(iso2: &str) -> String {
    let mut out = String::new();
    for ch in iso2.chars().filter(|c| c.is_ascii_alphabetic()).take(2) {
        let upper = ch.to_ascii_uppercase() as u32;
        if let Some(sym) = char::from_u32(0x1F1E6 + (upper - 'A' as u32)) {
            out.push(sym);
        }
    }
    out
}

async fn fetch(client: &reqwest::Client, url: &str, query: &[(&str, String)]) -> Option<Value> {
    let resp = client.get(url).query(query).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json().await.ok()
}

fn error_payload(title: &str, text: String) -> MessagePayload {
    MessagePayload::new()
        .card(error_card(title, text))
        .buttons(vec![Button::action("help:page:6", "ℹ️ Help")])
}

async fn build_payload(ctx: &Ctx, name: &str) -> MessagePayload {
    let name = name.trim();
    if name.is_empty() {
        return error_payload("Which country?", "Try /country name:Spain".to_string());
    }
    let response = ctx
        .bot
        .http
        .get("https://countriesnow.space/api/v0.1/countries/capital/q")
        .query(&[("country", name.to_string())])
        .send()
        .await;
    let response = match response {
        Ok(r) => r,
        Err(err) => {
            return error_payload(
                "Country lookup failed",
                format!("Could not reach the country service: {err}"),
            );
        }
    };
    let data: Value = response.json().await.unwrap_or(Value::Null);
    let failed = data.get("error").and_then(|v| v.as_bool()).unwrap_or(true);
    let info = data.get("data").cloned().unwrap_or(Value::Null);
    if failed || info.is_null() {
        return error_payload(
            "Country not found",
            format!(
                "I couldn't find \"{}\". Check the spelling or try the English name.",
                truncate(name, 60)
            ),
        );
    }
    let canonical = info
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(name)
        .to_string();
    let capital = info
        .get("capital")
        .and_then(|v| v.as_str())
        .unwrap_or("—")
        .to_string();
    let iso2 = info
        .get("iso2")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let iso3 = info
        .get("iso3")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let flag = flag_emoji(&iso2);

    let currency = fetch(
        &ctx.bot.http,
        "https://countriesnow.space/api/v0.1/countries/currency/q",
        &[("country", canonical.clone())],
    )
    .await
    .and_then(|v| {
        v.get("data")
            .and_then(|d| d.get("currency"))
            .and_then(|c| c.as_str())
            .map(|s| s.to_string())
    });
    let dial = fetch(
        &ctx.bot.http,
        "https://countriesnow.space/api/v0.1/countries/codes/q",
        &[("country", canonical.clone())],
    )
    .await
    .and_then(|v| {
        v.get("data")
            .and_then(|d| d.get("dial_code"))
            .and_then(|c| c.as_str())
            .map(|s| s.to_string())
    });
    let population = if iso3.len() == 3 {
        fetch(
            &ctx.bot.http,
            &format!("https://api.worldbank.org/v2/country/{iso3}/indicator/SP.POP.TOTL"),
            &[("format", "json".to_string()), ("mrnev", "1".to_string())],
        )
        .await
        .and_then(|v| {
            let entry = v.get(1)?.as_array()?.first()?.clone();
            let value = entry.get("value")?.as_i64()?;
            let year = entry
                .get("date")
                .and_then(|d| d.as_str())
                .unwrap_or("")
                .to_string();
            Some((value, year))
        })
    } else {
        None
    };

    let mut card = Card::new(format!("{flag} Country · {canonical}"))
        .text(format!("{flag} {canonical} — capital: {capital}"))
        .color(BLUE)
        .field("Country", canonical.clone())
        .field("Flag", format!("{flag} {iso2}"))
        .field("Capital", capital)
        .field("Currency", currency.unwrap_or_else(|| "—".to_string()))
        .field("Dial code", dial.unwrap_or_else(|| "—".to_string()));
    if let Some((value, year)) = population {
        let label = if year.is_empty() {
            "Population".to_string()
        } else {
            format!("Population ({year})")
        };
        card = card.field(label, format_int(value));
    }
    if !iso2.is_empty() || !iso3.is_empty() {
        card = card.field("ISO codes", format!("{iso2} · {iso3}"));
    }
    card = card.footer("All In One · country info");
    let encoded = STANDARD.encode(canonical.as_bytes());
    MessagePayload::new().card(card).buttons(vec![
        Button::action(format!("country:refresh:{encoded}"), "🔄 Refresh"),
        Button::action("help:page:6", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let name = ctx.arg_str("name").unwrap_or_default();
        ctx.reply(build_payload(&ctx, &name).await).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(3, ':').collect();
    if parts.get(1).copied() == Some("refresh")
        && let Some(encoded) = parts.get(2).copied()
        && let Ok(bytes) = STANDARD.decode(encoded.as_bytes())
    {
        let name = String::from_utf8_lossy(&bytes).to_string();
        ctx.update(build_payload(&ctx, &name).await).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_flag_emoji() {
        assert_eq!(flag_emoji("ES"), "🇪🇸");
        assert_eq!(flag_emoji("jp"), "🇯🇵");
        assert_eq!(flag_emoji(""), "");
    }
}
