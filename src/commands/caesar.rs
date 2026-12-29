use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, TEAL, error_card};
use crate::util::truncate;
use anyhow::Result;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "caesar",
        about: "Encode or decode text with the Caesar cipher",
        usage: "/caesar text:<text> [action:<encode|decode>] [shift:<3>]",
        example: "/caesar text:Hello action:encode shift:3",
        category: Category::Text,
        options: vec![
            CommandOptionDef::text("text", "Text to transform", true),
            CommandOptionDef::text("action", "Encode or decode (default encode)", false)
                .with_choices(&["encode", "decode"]),
            CommandOptionDef::number("shift", "How many letters to shift (default 3)", false),
        ],
        handler,
    }
}

pub fn shift_text(text: &str, shift: i32) -> String {
    let shift = shift.rem_euclid(26);
    text.chars()
        .map(|c| {
            if c.is_ascii_lowercase() {
                (((c as u8 - b'a') as i32 + shift).rem_euclid(26) as u8 + b'a') as char
            } else if c.is_ascii_uppercase() {
                (((c as u8 - b'A') as i32 + shift).rem_euclid(26) as u8 + b'A') as char
            } else {
                c
            }
        })
        .collect()
}

fn build_payload(text: &str, action: &str, shift: i64) -> MessagePayload {
    let help = Button::action("help:page:5", "ℹ️ Help");
    if text.is_empty() {
        return MessagePayload::new()
            .card(
                error_card(
                    "What should I encrypt?",
                    "Try /caesar text:Hello action:encode shift:3",
                )
                .field("Actions", "encode · decode"),
            )
            .buttons(vec![help]);
    }
    if text.chars().count() > 500 {
        return MessagePayload::new()
            .card(error_card(
                "That's too much text",
                "Keep it under 500 characters.",
            ))
            .buttons(vec![help]);
    }
    let shift = shift.clamp(-1000, 1000) as i32;
    let (output, effective) = match action {
        "encode" => (shift_text(text, shift), shift.rem_euclid(26)),
        "decode" => (shift_text(text, -shift), (-shift).rem_euclid(26)),
        _ => {
            return MessagePayload::new()
                .card(error_card(
                    "Unknown action",
                    "Use action:encode or action:decode.",
                ))
                .buttons(vec![help]);
        }
    };
    let changed = text.chars().filter(|c| c.is_ascii_alphabetic()).count();
    let card = Card::new("🔐 Caesar Cipher")
        .text(format!("Shifted by {effective} letters"))
        .color(TEAL)
        .field("Action", action)
        .field("Shift", shift.to_string())
        .field("Effective shift", effective.to_string())
        .field("Input", truncate(text, 300))
        .field("Output", truncate(&output, 500))
        .field("Letters shifted", changed.to_string())
        .footer("All In One · caesar cipher");
    let mut buttons = Vec::new();
    let next_action = if action == "encode" {
        "decode"
    } else {
        "encode"
    };
    let encoded = STANDARD.encode(output.as_bytes());
    if encoded.len() <= 70 {
        buttons.push(Button::action(
            format!("caesar:run:{next_action}:{shift}:{encoded}"),
            if next_action == "decode" {
                "🔁 Decode result"
            } else {
                "🔁 Encode result"
            },
        ));
    }
    buttons.push(help);
    MessagePayload::new().card(card).buttons(buttons)
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let text = ctx.arg_str("text").unwrap_or_default();
        let action = ctx
            .arg_str("action")
            .map(|a| a.to_lowercase())
            .unwrap_or_else(|| "encode".to_string());
        let shift = ctx.arg_i64("shift").unwrap_or(3);
        ctx.reply(build_payload(&text, &action, shift)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(5, ':').collect();
    if parts.get(1).copied() == Some("run")
        && let (Some(action), Some(shift), Some(encoded)) = (
            parts.get(2).copied(),
            parts.get(3).and_then(|s| s.parse::<i64>().ok()),
            parts.get(4).copied(),
        )
        && let Ok(bytes) = STANDARD.decode(encoded.as_bytes())
    {
        let text = String::from_utf8_lossy(&bytes).to_string();
        ctx.update(build_payload(&text, action, shift)).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifts_letters_and_keeps_symbols() {
        assert_eq!(shift_text("Hello, World!", 3), "Khoor, Zruog!");
        assert_eq!(shift_text("Khoor, Zruog!", -3), "Hello, World!");
        assert_eq!(shift_text("abc", 26), "abc");
        assert_eq!(shift_text("xyz", 3), "abc");
    }
}
