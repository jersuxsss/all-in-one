use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, PURPLE, error_card};
use crate::util::truncate;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "vaporwave",
        about: "Turn text into fullwidth vaporwave aesthetics or back",
        usage: "/vaporwave text:<text> [action:<encode|decode>]",
        example: "/vaporwave text:Good vibes",
        category: Category::Text,
        options: vec![
            CommandOptionDef::text("text", "Text to stylize or decode", true),
            CommandOptionDef::text(
                "action",
                "encode or decode (auto-detected if omitted)",
                false,
            )
            .with_choices(&["encode", "decode"]),
        ],
        handler,
    }
}

pub fn vaporwave(text: &str) -> String {
    text.chars()
        .map(|c| {
            let cp = c as u32;
            if (0x21..=0x7E).contains(&cp) {
                char::from_u32(cp + 0xFEE0).unwrap_or(c)
            } else if c == ' ' {
                '\u{3000}'
            } else {
                c
            }
        })
        .collect()
}

pub fn devaporwave(text: &str) -> String {
    text.chars()
        .map(|c| {
            let cp = c as u32;
            if (0xFF01..=0xFF5E).contains(&cp) {
                char::from_u32(cp - 0xFEE0).unwrap_or(c)
            } else if c == '\u{3000}' {
                ' '
            } else {
                c
            }
        })
        .collect()
}

fn looks_vaporwave(text: &str) -> bool {
    text.chars()
        .any(|c| (0xFF01..=0xFF5E).contains(&(c as u32)) || c == '\u{3000}')
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let text = ctx.arg_str("text").unwrap_or_default();
        if text.is_empty() {
            ctx.reply(MessagePayload::new().card(error_card(
                "What should I stylize?",
                "Try /vaporwave text:Good vibes",
            )))
            .await?;
            return Ok(());
        }
        if text.chars().count() > 300 {
            ctx.reply(MessagePayload::new().card(error_card(
                "That's too much text",
                "Keep it under 300 characters.",
            )))
            .await?;
            return Ok(());
        }
        let action = ctx
            .arg_str("action")
            .map(|a| a.to_lowercase())
            .unwrap_or_else(|| {
                if looks_vaporwave(&text) {
                    "decode".to_string()
                } else {
                    "encode".to_string()
                }
            });
        let (styled, label) = match action.as_str() {
            "encode" => (vaporwave(&text), "Encode"),
            "decode" => (devaporwave(&text), "Decode"),
            _ => {
                ctx.reply(MessagePayload::new().card(error_card(
                    "Unknown action",
                    "Use action:encode or action:decode.",
                )))
                .await?;
                return Ok(());
            }
        };
        let card = Card::new("🌴 Vaporwave")
            .text(truncate(&styled, 400))
            .color(PURPLE)
            .field("Action", label)
            .field("Original", truncate(&text, 300))
            .field("Result", truncate(&styled, 400))
            .field("Characters", text.chars().count().to_string())
            .footer("All In One · text tools");
        ctx.reply(
            MessagePayload::new()
                .card(card)
                .buttons(vec![Button::action("help:page:5", "ℹ️ Help")]),
        )
        .await?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_ascii_to_fullwidth() {
        assert_eq!(vaporwave("Hi!"), "Ｈｉ！");
        assert_eq!(vaporwave("a b"), "ａ　ｂ");
        assert_eq!(vaporwave("ñ"), "ñ");
    }

    #[test]
    fn decodes_fullwidth_back_to_ascii() {
        assert_eq!(devaporwave("Ｈｉ！"), "Hi!");
        assert_eq!(devaporwave("ａ　ｂ"), "a b");
        assert_eq!(devaporwave(&vaporwave("Good vibes")), "Good vibes");
    }
}
