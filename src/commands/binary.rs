use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, TEAL, error_card};
use crate::util::truncate;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "binary",
        about: "Encode text to binary or decode binary back to text",
        usage: "/binary text:<text> [action:<encode|decode>]",
        example: "/binary text:Hello action:encode",
        category: Category::Text,
        options: vec![
            CommandOptionDef::text("text", "Text to encode, or binary digits to decode", true),
            CommandOptionDef::text(
                "action",
                "Encode or decode (auto-detected if omitted)",
                false,
            )
            .with_choices(&["encode", "decode"]),
        ],
        handler,
    }
}

pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| format!("{b:08b}"))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn decode(input: &str) -> Option<String> {
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.is_empty()
        || !cleaned.len().is_multiple_of(8)
        || !cleaned.chars().all(|c| c == '0' || c == '1')
    {
        return None;
    }
    let bytes: Vec<u8> = cleaned
        .as_bytes()
        .chunks(8)
        .map(|chunk| {
            chunk
                .iter()
                .fold(0u8, |acc, b| (acc << 1) | if *b == b'1' { 1 } else { 0 })
        })
        .collect();
    String::from_utf8(bytes).ok()
}

fn looks_binary(text: &str) -> bool {
    let cleaned: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    !cleaned.is_empty()
        && cleaned.len().is_multiple_of(8)
        && cleaned.chars().all(|c| c == '0' || c == '1')
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let text = ctx.arg_str("text").unwrap_or_default();
        if text.is_empty() {
            ctx.reply(MessagePayload::new().card(error_card(
                "What should I convert?",
                "Try /binary text:Hello action:encode",
            )))
            .await?;
            return Ok(());
        }
        let action = ctx
            .arg_str("action")
            .map(|a| a.to_lowercase())
            .unwrap_or_else(|| {
                if looks_binary(&text) {
                    "decode".to_string()
                } else {
                    "encode".to_string()
                }
            });
        let (output, label) = match action.as_str() {
            "encode" => {
                if text.chars().count() > 600 {
                    ctx.reply(MessagePayload::new().card(error_card(
                        "That's too much text",
                        "Keep it under 600 characters so the output stays readable.",
                    )))
                    .await?;
                    return Ok(());
                }
                (encode(&text), "Text → Binary")
            }
            "decode" => {
                if text.chars().count() > 6000 {
                    ctx.reply(MessagePayload::new().card(error_card(
                        "That's too much binary",
                        "Keep it under 6000 digits.",
                    )))
                    .await?;
                    return Ok(());
                }
                match decode(&text) {
                    Some(decoded) => (decoded, "Binary → Text"),
                    None => {
                        ctx.reply(MessagePayload::new().card(error_card(
                            "That doesn't look like binary",
                            "Use groups of 8 bits made of 0s and 1s, like 01001000 01101001.",
                        )))
                        .await?;
                        return Ok(());
                    }
                }
            }
            _ => {
                ctx.reply(MessagePayload::new().card(error_card(
                    "Unknown action",
                    "Use action:encode or action:decode.",
                )))
                .await?;
                return Ok(());
            }
        };
        let card = Card::new("🧮 Binary Converter")
            .text(label)
            .color(TEAL)
            .field("Input", truncate(&text, 300))
            .field("Output", truncate(&output, 800))
            .footer("All In One · binary");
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
    fn encodes_and_decodes() {
        assert_eq!(encode("Hi"), "01001000 01101001");
        assert_eq!(decode("01001000 01101001").as_deref(), Some("Hi"));
        assert_eq!(decode("0100100001101001").as_deref(), Some("Hi"));
        assert_eq!(decode("0100100"), None);
        assert_eq!(decode("01001002"), None);
        assert!(looks_binary("01001000 01101001"));
        assert!(!looks_binary("Hello"));
    }
}
