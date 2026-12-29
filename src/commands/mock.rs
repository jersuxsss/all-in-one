use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{AMBER, MessagePayload, error_card};
use crate::util::truncate;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "mock",
        about: "Turn text into SpongeBob-style mocking text",
        usage: "/mock text:<text> [start:<lower|upper>]",
        example: "/mock text:This is totally fine",
        category: Category::Text,
        options: vec![
            CommandOptionDef::text("text", "Text to mock", true),
            CommandOptionDef::text(
                "start",
                "Start with lowercase or uppercase (default lower)",
                false,
            )
            .with_choices(&["lower", "upper"]),
        ],
        handler,
    }
}

#[cfg(test)]
pub fn mock(text: &str) -> String {
    mock_with(text, false)
}

pub fn mock_with(text: &str, upper_first: bool) -> String {
    let mut upper = upper_first;
    let mut out = String::new();
    for c in text.chars() {
        if c.is_alphabetic() {
            if upper {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            upper = !upper;
        } else {
            out.push(c);
        }
    }
    out
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let text = ctx.arg_str("text").unwrap_or_default();
        if text.is_empty() {
            ctx.reply(MessagePayload::new().card(error_card(
                "What should I mock?",
                "Try /mock text:This is totally fine",
            )))
            .await?;
            return Ok(());
        }
        if text.chars().count() > 500 {
            ctx.reply(MessagePayload::new().card(error_card(
                "That's too much text",
                "Keep it under 500 characters.",
            )))
            .await?;
            return Ok(());
        }
        let upper_first = ctx
            .arg_str("start")
            .map(|s| s.eq_ignore_ascii_case("upper"))
            .unwrap_or(false);
        let mocked = mock_with(&text, upper_first);
        let upper_count = mocked.chars().filter(|c| c.is_uppercase()).count();
        let lower_count = mocked.chars().filter(|c| c.is_lowercase()).count();
        let card = Card::new("🙃 Mocking Text")
            .text(truncate(&mocked, 400))
            .color(AMBER)
            .field("Original", truncate(&text, 300))
            .field("Mocked", truncate(&mocked, 400))
            .field(
                "Starts with",
                if upper_first {
                    "Uppercase"
                } else {
                    "Lowercase"
                },
            )
            .field("Uppercase letters", upper_count.to_string())
            .field("Lowercase letters", lower_count.to_string())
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
    fn alternates_case_on_letters() {
        assert_eq!(mock("hello"), "hElLo");
        assert_eq!(mock("ab cd"), "aB cD");
        assert_eq!(mock("123!"), "123!");
    }
}
