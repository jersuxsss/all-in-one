use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{GREEN, MessagePayload, error_card};
use crate::util::format_money;
use anyhow::Result;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "currency",
        about: "Convert between world currencies with live exchange rates",
        usage: "/currency from:<USD> to:<EUR> [amount:<100>]",
        example: "/currency from:USD to:EUR amount:100",
        category: Category::Lookups,
        options: vec![
            CommandOptionDef::text("from", "Currency code to convert from, e.g. USD", true),
            CommandOptionDef::text("to", "Currency code to convert to, e.g. EUR", true),
            CommandOptionDef::number("amount", "Amount to convert (default 1)", false),
        ],
        handler,
    }
}

fn valid_code(code: &str) -> bool {
    code.len() == 3 && code.chars().all(|c| c.is_ascii_alphabetic())
}

fn error_payload(title: &str, text: String) -> MessagePayload {
    MessagePayload::new()
        .card(error_card(title, text))
        .buttons(vec![Button::action("help:page:6", "ℹ️ Help")])
}

async fn build_payload(ctx: &Ctx, from: &str, to: &str, amount: f64) -> MessagePayload {
    let from = from.trim().to_uppercase();
    let to = to.trim().to_uppercase();
    if !valid_code(&from) || !valid_code(&to) {
        return error_payload(
            "I need two currency codes",
            "Use three-letter codes like /currency from:USD to:EUR amount:100".to_string(),
        );
    }
    if !(amount > 0.0 && amount <= 1_000_000_000_000.0) {
        return error_payload(
            "That amount looks off",
            "Use a positive number, like /currency from:USD to:EUR amount:100".to_string(),
        );
    }
    let help = Button::action("help:page:6", "ℹ️ Help");
    if from == to {
        let card = Card::new("💱 Currency Converter")
            .text(format!("{:.2} {} = {:.2} {}", amount, from, amount, to))
            .color(GREEN)
            .field("Pair", format!("{from} → {to}"))
            .field("Amount", format!("{:.2} {}", amount, from))
            .field("Converted", format!("{:.2} {}", amount, to))
            .field("Rate", format!("1 {from} = 1.0000 {to}"))
            .field("Inverse rate", format!("1 {to} = 1.0000 {from}"))
            .field("Note", "Same currency")
            .footer("All In One · currency");
        return MessagePayload::new().card(card).buttons(vec![
            Button::action(
                format!("currency:refresh:{from}:{to}:{amount}"),
                "🔄 Refresh",
            ),
            help,
        ]);
    }
    let response = ctx
        .bot
        .http
        .get("https://api.frankfurter.app/latest")
        .query(&[
            ("amount", format!("{amount}")),
            ("from", from.clone()),
            ("to", to.clone()),
        ])
        .send()
        .await;
    let response = match response {
        Ok(r) => r,
        Err(err) => {
            return error_payload(
                "Currency lookup failed",
                format!("Could not reach the exchange rate service: {err}"),
            );
        }
    };
    let status = response.status();
    let data: Value = response.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        let message = data
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown currency code");
        return error_payload(
            "Could not convert",
            format!("{message}. Try codes like USD, EUR, GBP, JPY or MXN."),
        );
    }
    let Some(converted) = data
        .get("rates")
        .and_then(|r| r.get(&to))
        .and_then(|v| v.as_f64())
    else {
        return error_payload(
            "Could not convert",
            "That currency pair isn't available. Try codes like USD, EUR, GBP, JPY or MXN."
                .to_string(),
        );
    };
    let rate = converted / amount;
    let date = data.get("date").and_then(|v| v.as_str()).unwrap_or("today");
    let mut card = Card::new("💱 Currency Converter")
        .text(format!(
            "{} {from} = {} {to}",
            format_money(amount),
            format_money(converted)
        ))
        .color(GREEN)
        .field("Pair", format!("{from} → {to}"))
        .field("Amount", format!("{} {from}", format_money(amount)))
        .field("Converted", format!("{} {to}", format_money(converted)))
        .field("Rate", format!("1 {from} = {rate:.4} {to}"))
        .field("Date", date.to_string());
    if rate > 0.0 {
        card = card.field("Inverse rate", format!("1 {to} = {:.4} {from}", 1.0 / rate));
    }
    card = card.footer("Frankfurter · All In One");
    MessagePayload::new().card(card).buttons(vec![
        Button::action(
            format!("currency:swap:{from}:{to}:{amount}"),
            "🔄 Swap currencies",
        ),
        Button::action(
            format!("currency:refresh:{from}:{to}:{amount}"),
            "🔁 Refresh",
        ),
        help,
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let amount = ctx.arg_f64("amount").unwrap_or(1.0);
        let from = ctx.arg_str("from").unwrap_or_default();
        let to = ctx.arg_str("to").unwrap_or_default();
        ctx.reply(build_payload(&ctx, &from, &to, amount).await)
            .await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(5, ':').collect();
    let action = parts.get(1).copied().unwrap_or("");
    if action != "swap" && action != "refresh" {
        return Ok(());
    }
    let Some(from) = parts.get(2).copied() else {
        return Ok(());
    };
    let Some(to) = parts.get(3).copied() else {
        return Ok(());
    };
    let amount = parts
        .get(4)
        .and_then(|a| a.parse::<f64>().ok())
        .unwrap_or(1.0);
    let (from, to) = if action == "swap" {
        (to, from)
    } else {
        (from, to)
    };
    ctx.update(build_payload(&ctx, from, to, amount).await)
        .await?;
    Ok(())
}
