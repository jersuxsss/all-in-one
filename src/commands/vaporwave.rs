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
        about: "Turn text into fullwidth vaporwave aesthetics",
        usage: "/vaporwave text:<text>",
        example: "/vaporwave text:Good vibes",
        category: Category::Text,
        options: vec![CommandOptionDef::text("text", "Text to stylize", true)],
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
        let styled = vaporwave(&text);
        let card = Card::new("🌴 Vaporwave")
            .text(truncate(&styled, 400))
            .color(PURPLE)
            .field("Original", truncate(&text, 300))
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
}
