use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{AMBER, MessagePayload, error_card};
use crate::util::{format_compact, format_money};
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

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let raw_coin = ctx.arg_str("coin").unwrap_or_default();
        if raw_coin.is_empty() {
            ctx.reply(MessagePayload::new().card(error_card(
                "Which coin?",
                "Try /crypto coin:bitcoin or /crypto coin:btc",
            )))
            .await?;
            return Ok(());
        }
        let id = coin_id(&raw_coin);
        if !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            ctx.reply(MessagePayload::new().card(error_card(
                "That coin name doesn't look right",
                "Use a name or ticker like bitcoin, btc, ethereum or solana.",
            )))
            .await?;
            return Ok(());
        }
        let currency = ctx
            .arg_str("currency")
            .unwrap_or_else(|| "usd".to_string())
            .to_lowercase();
        if !(2..=6).contains(&currency.len())
            || !currency.chars().all(|c| c.is_ascii_alphanumeric())
        {
            ctx.reply(MessagePayload::new().card(error_card(
                "That quote currency doesn't look right",
                "Use a code like usd, eur or gbp.",
            )))
            .await?;
            return Ok(());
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
            ])
            .send()
            .await;
        let response = match response {
            Ok(r) => r,
            Err(err) => {
                ctx.reply(MessagePayload::new().card(error_card(
                    "Crypto lookup failed",
                    format!("Could not reach CoinGecko: {err}"),
                )))
                .await?;
                return Ok(());
            }
        };
        let status = response.status();
        let data: Value = response.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            ctx.reply(MessagePayload::new().card(error_card(
                "Crypto lookup failed",
                "The price service is busy right now. Try again in a moment.",
            )))
            .await?;
            return Ok(());
        }
        let Some(entry) = data.get(&id) else {
            ctx.reply(
                MessagePayload::new().card(error_card(
                    "Coin not found",
                    format!(
                        "I couldn't find \"{raw_coin}\". Try a CoinGecko id like bitcoin, ethereum or solana."
                    ),
                )),
            )
            .await?;
            return Ok(());
        };
        let Some(price) = entry.get(&currency).and_then(|v| v.as_f64()) else {
            ctx.reply(MessagePayload::new().card(error_card(
                "Price not available",
                format!("No {currency} price for that coin. Try currency:usd."),
            )))
            .await?;
            return Ok(());
        };
        let change = entry
            .get(format!("{currency}_24h_change"))
            .and_then(|v| v.as_f64());
        let market_cap = entry
            .get(format!("{currency}_market_cap"))
            .and_then(|v| v.as_f64());
        let cur = currency.to_uppercase();
        let name = pretty_coin(&id);
        let mut card = Card::new(format!("🪙 {name}"))
            .text(format!("{} {cur}", format_price(price)))
            .color(AMBER)
            .field("Coin", format!("{name} ({id})"))
            .field("Price", format!("{} {cur}", format_price(price)));
        if let Some(change) = change {
            let arrow = if change >= 0.0 { "📈" } else { "📉" };
            card = card.field("24h change", format!("{arrow} {:+.2}%", change));
        }
        if let Some(cap) = market_cap {
            card = card.field("Market cap", format!("{} {cur}", format_compact(cap)));
        }
        card = card.footer("CoinGecko · All In One");
        ctx.reply(
            MessagePayload::new()
                .card(card)
                .buttons(vec![Button::action("help:page:6", "ℹ️ Help")]),
        )
        .await?;
        Ok(())
    })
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
