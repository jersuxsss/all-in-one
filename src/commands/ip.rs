use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, TEAL, error_card};
use crate::util::truncate;
use anyhow::Result;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "ip",
        about: "Look up location, ISP and network details for any IP address",
        usage: "/ip address:<8.8.8.8>",
        example: "/ip address:8.8.8.8",
        category: Category::Lookups,
        options: vec![CommandOptionDef::text(
            "address",
            "IPv4 or IPv6 address, e.g. 8.8.8.8",
            true,
        )],
        handler,
    }
}

fn field(v: &Value, path: &[&str]) -> String {
    let mut current = v;
    for key in path {
        match current.get(*key) {
            Some(next) => current = next,
            None => return String::new(),
        }
    }
    current
        .as_str()
        .map(|s| s.trim().to_string())
        .or_else(|| current.as_i64().map(|n| n.to_string()))
        .or_else(|| current.as_f64().map(|n| n.to_string()))
        .unwrap_or_default()
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let address = ctx.arg_str("address").unwrap_or_default();
        if address.is_empty()
            || address.len() > 45
            || address.chars().any(|c| c.is_whitespace())
            || !(address.contains('.') || address.contains(':'))
        {
            ctx.reply(MessagePayload::new().card(error_card(
                "That doesn't look like an IP address",
                "Try /ip address:8.8.8.8 or /ip address:1.1.1.1",
            )))
            .await?;
            return Ok(());
        }
        let response = ctx
            .bot
            .http
            .get(format!("https://ipwho.is/{address}"))
            .send()
            .await;
        let response = match response {
            Ok(r) => r,
            Err(err) => {
                ctx.reply(MessagePayload::new().card(error_card(
                    "IP lookup failed",
                    format!("Could not reach ipwho.is: {err}"),
                )))
                .await?;
                return Ok(());
            }
        };
        let data: Value = response.json().await.unwrap_or(Value::Null);
        let success = data
            .get("success")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if !success {
            let message = data
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("Invalid IP address");
            ctx.reply(MessagePayload::new().card(error_card(
                "IP lookup failed",
                format!("{message}. Try a public IP like 8.8.8.8."),
            )))
            .await?;
            return Ok(());
        }
        let ip = field(&data, &["ip"]);
        let kind = field(&data, &["type"]);
        let continent = field(&data, &["continent"]);
        let country = field(&data, &["country"]);
        let country_code = field(&data, &["country_code"]);
        let region = field(&data, &["region"]);
        let city = field(&data, &["city"]);
        let postal = field(&data, &["postal"]);
        let lat = data.get("latitude").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let lon = data
            .get("longitude")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let isp = field(&data, &["connection", "isp"]);
        let org = field(&data, &["connection", "org"]);
        let asn = field(&data, &["connection", "asn"]);
        let timezone = field(&data, &["timezone", "id"]);
        let utc = field(&data, &["timezone", "utc"]);
        let flag = field(&data, &["flag", "emoji"]);
        let location = [city.as_str(), region.as_str(), country.as_str()]
            .iter()
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        let mut card = Card::new(format!("🌐 IP Lookup · {ip}"))
            .text(format!("{flag} {location}"))
            .color(TEAL)
            .field("IP", format!("{ip} ({kind})"))
            .field(
                "Location",
                if location.is_empty() {
                    "—".to_string()
                } else {
                    location
                },
            );
        if !continent.is_empty() {
            card = card.field("Continent", continent);
        }
        if !country.is_empty() {
            card = card.field(
                "Country",
                if country_code.is_empty() {
                    country.clone()
                } else {
                    format!("{country} ({country_code})")
                },
            );
        }
        if !region.is_empty() {
            card = card.field("Region", region);
        }
        if !city.is_empty() {
            card = card.field("City", city);
        }
        if !postal.is_empty() {
            card = card.field("Postal code", postal);
        }
        if !isp.is_empty() {
            card = card.field("ISP", truncate(&isp, 80));
        }
        if !org.is_empty() && org != isp {
            card = card.field("Organization", truncate(&org, 80));
        }
        if !asn.is_empty() {
            card = card.field("ASN", format!("AS{asn}"));
        }
        if !timezone.is_empty() {
            card = card.field("Timezone", format!("{timezone} (UTC{utc})"));
        }
        card = card
            .field("Coordinates", format!("{lat:.4}, {lon:.4}"))
            .footer("ipwho.is · All In One");
        let mut buttons = Vec::new();
        if lat != 0.0 || lon != 0.0 {
            buttons.push(Button::link(
                "🗺️ Open map",
                format!("https://www.openstreetmap.org/?mlat={lat}&mlon={lon}#map=10/{lat}/{lon}"),
            ));
        }
        buttons.push(Button::action("help:page:6", "ℹ️ Help"));
        ctx.reply(MessagePayload::new().card(card).buttons(buttons))
            .await?;
        Ok(())
    })
}
