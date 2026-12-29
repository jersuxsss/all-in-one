use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{AMBER, MessagePayload, error_card};
use crate::util::{format_compact, format_money, human_ts};
use anyhow::Result;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

const ALIASES: &[(&str, &str)] = &[
    ("btc", "bitcoin"),
    ("eth", "ethereum"),
    ("sol", "solana"),
    ("xrp", "ripple"),
    ("ada", "cardano"),
    ("doge", "dogecoin"),
    ("dot", "polkadot"),
    ("ltc", "litecoin"),
    ("bnb", "binancecoin"),
    ("avax", "avalanche-2"),
    ("link", "chainlink"),
    ("trx", "tron"),
    ("shib", "shiba-inu"),
    ("ton", "the-open-network"),
    ("usdt", "tether"),
    ("usdc", "usd-coin"),
    ("matic", "matic-network"),
    ("atom", "cosmos"),
    ("xlm", "stellar"),
    ("etc", "ethereum-classic"),
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "crypto",
        about: "Check live cryptocurrency prices and 24h changes",
        usage: "/crypto coin:<bitcoin> [currency:<usd>]",
        example: "/crypto coin:bitcoin currency:usd",
        category: Category::Lookups,
        options: vec![
            CommandOptionDef::text(
                "coin",
                "Coin name or ticker, e.g. bitcoin, btc, eth, solana",
                true,
            ),
            CommandOptionDef::text("currency", "Quote currency (default usd)", false),
        ],
        handler,
    }
}

pub fn coin_id(input: &str) -> String {
    let lower = input.trim().to_lowercase();
    ALIASES
        .iter()
        .find(|(alias, _)| *alias == lower)
        .map(|(_, id)| id.to_string())
        .unwrap_or(lower)
}

fn pretty_coin(id: &str) -> String {
    id.split('-')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_price(value: f64) -> String {
    if value >= 1.0 {
        format_money(value)
    } else {
        let s = format!("{value:.8}");
        let trimmed = s.trim_end_matches('0');

        if trimmed.ends_with('.') {
            format!("{trimmed}00")
        } else if trimmed.split('.').nth(1).map(|d| d.len()).unwrap_or(0) < 2 {
            format!("{trimmed}0")
        } else {
            trimmed.to_string()
        }
    }
}

fn error_payload(title: &str, text: String) -> MessagePayload {
    MessagePayload::new()
        .card(error_card(title, text))
        .buttons(vec![Button::action("help:page:6", "ℹ️ Help")])
}

async fn build_payload(ctx: &Ctx, raw_coin: &str, currency: &str) -> MessagePayload {
    let raw_coin = raw_coin.trim();
    if raw_coin.is_empty() {
        return error_payload(
            "Which coin?",
            "Try /crypto coin:bitcoin or /crypto coin:btc".to_string(),
        );
    }
    let id = coin_id(raw_coin);
    if !id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return error_payload(
            "That coin name doesn't look right",
            "Use a name or ticker like bitcoin, btc, ethereum or solana.".to_string(),
        );
    }
    let currency = if currency.trim().is_empty() {
        "usd".to_string()
    } else {
        currency.trim().to_lowercase()
    };
    if !(2..=6).contains(&currency.len()) || !currency.chars().all(|c| c.is_ascii_alphanumeric()) {
        return error_payload(
            "That quote currency doesn't look right",
            "Use a code like usd, eur or gbp.".to_string(),
        );
    }
    let response = ctx
        .bot
        .http
        .get("https://api.coingecko.com/api/v3/simple/price")
        .query(&[
            ("ids", id.clone()),
            ("vs_currencies", currency.clone()),
            ("include_24hr_change", "true".to_string()),
            ("include_market_cap", "true".to_string()),
            ("include_last_updated_at", "true".to_string()),
        ])
        .send()
        .await;
    let response = match response {
        Ok(r) => r,
        Err(err) => {
            return error_payload(
                "Crypto lookup failed",
                format!("Could not reach CoinGecko: {err}"),
            );
        }
    };
    let status = response.status();
    let data: Value = response.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        return error_payload(
            "Crypto lookup failed",
            "The price service is busy right now. Try again in a moment.".to_string(),
        );
    }
    let Some(entry) = data.get(&id) else {
        return error_payload(
            "Coin not found",
            format!(
                "I couldn't find \"{raw_coin}\". Try a CoinGecko id like bitcoin, ethereum or solana."
            ),
        );
    };
    let Some(price) = entry.get(&currency).and_then(|v| v.as_f64()) else {
        return error_payload(
            "Price not available",
            format!("No {currency} price for that coin. Try currency:usd."),
        );
    };
    let change = entry
        .get(format!("{currency}_24h_change"))
        .and_then(|v| v.as_f64());
    let market_cap = entry
        .get(format!("{currency}_market_cap"))
        .and_then(|v| v.as_f64());
    let updated = entry.get("last_updated_at").and_then(|v| v.as_i64());
    let cur = currency.to_uppercase();
    let name = pretty_coin(&id);
    let mut card = Card::new(format!("🪙 {name}"))
        .text(format!("{} {cur}", format_price(price)))
        .color(AMBER)
        .field("Coin", format!("{name} ({id})"))
        .field("Price", format!("{} {cur}", format_price(price)))
        .field("Quote currency", cur.clone());
    if let Some(change) = change {
        let (arrow, direction) = if change > 0.0 {
            ("📈", "Up")
        } else if change < 0.0 {
            ("📉", "Down")
        } else {
            ("➡️", "Flat")
        };
        card = card
            .field("24h change", format!("{arrow} {:+.2}%", change))
            .field("24h direction", direction);
    }
    if let Some(cap) = market_cap {
        card = card.field("Market cap", format!("{} {cur}", format_compact(cap)));
    }
    if let Some(updated) = updated {
        card = card.field("Updated", human_ts(updated));
    }
    card = card.footer("CoinGecko · All In One");
    MessagePayload::new().card(card).buttons(vec![
        Button::action(format!("crypto:refresh:{id}:{currency}"), "🔄 Refresh"),
        Button::action("help:page:6", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let raw_coin = ctx.arg_str("coin").unwrap_or_default();
        let currency = ctx.arg_str("currency").unwrap_or_else(|| "usd".to_string());
        ctx.reply(build_payload(&ctx, &raw_coin, &currency).await)
            .await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(4, ':').collect();
    if parts.get(1).copied() == Some("refresh")
        && let (Some(id), Some(currency)) = (parts.get(2).copied(), parts.get(3).copied())
    {
        ctx.update(build_payload(&ctx, id, currency).await).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_aliases_and_formats_prices() {
        assert_eq!(coin_id("BTC"), "bitcoin");
        assert_eq!(coin_id("eth"), "ethereum");
        assert_eq!(coin_id("solana"), "solana");
        assert_eq!(pretty_coin("shiba-inu"), "Shiba Inu");
        assert_eq!(format_price(49795.0), "49,795.00");
        assert_eq!(format_price(0.00012345), "0.00012345");
        assert_eq!(format_price(0.5), "0.50");
    }
}
