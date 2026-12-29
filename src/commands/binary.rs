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

fn build_payload(text: &str, action: &str) -> MessagePayload {
    let help = Button::action("help:page:5", "ℹ️ Help");
    if text.is_empty() {
        return MessagePayload::new()
            .card(
                error_card(
                    "What should I convert?",
                    "Try /binary text:Hello action:encode",
                )
                .field("Actions", "encode · decode (auto-detected when omitted)"),
            )
            .buttons(vec![help]);
    }
    let (output, label) = match action {
        "encode" => {
            if text.chars().count() > 600 {
                return MessagePayload::new()
                    .card(error_card(
                        "That's too much text",
                        "Keep it under 600 characters so the output stays readable.",
                    ))
                    .buttons(vec![help]);
            }
            (encode(text), "Text → Binary")
        }
        "decode" => {
            if text.chars().count() > 6000 {
                return MessagePayload::new()
                    .card(error_card(
                        "That's too much binary",
                        "Keep it under 6000 digits.",
                    ))
                    .buttons(vec![help]);
            }
            match decode(text) {
                Some(decoded) => (decoded, "Binary → Text"),
                None => {
                    return MessagePayload::new()
                        .card(error_card(
                            "That doesn't look like binary",
                            "Use groups of 8 bits made of 0s and 1s, like 01001000 01101001.",
                        ))
                        .buttons(vec![help]);
                }
            }
        }
        _ => {
            return MessagePayload::new()
                .card(error_card(
                    "Unknown action",
                    "Use action:encode or action:decode.",
                ))
                .buttons(vec![help]);
        }
    };
    let card = Card::new("🧮 Binary Converter")
        .text(label)
        .color(TEAL)
        .field("Action", action)
        .field("Input", truncate(text, 300))
        .field("Output", truncate(&output, 800))
        .field("Input length", text.chars().count().to_string())
        .field("Output length", output.chars().count().to_string())
        .field("Input bytes", text.len().to_string())
        .field("Output bytes", output.len().to_string())
        .footer("All In One · binary");
    let mut buttons = Vec::new();
    let next_action = if action == "encode" {
        "decode"
    } else {
        "encode"
    };
    let encoded = STANDARD.encode(output.as_bytes());
    if encoded.len() <= 80 {
        buttons.push(Button::action(
            format!("binary:run:{next_action}:{encoded}"),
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
            .unwrap_or_else(|| {
                if looks_binary(&text) {
                    "decode".to_string()
                } else {
                    "encode".to_string()
                }
            });
        ctx.reply(build_payload(&text, &action)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(4, ':').collect();
    if parts.get(1).copied() == Some("run")
        && let (Some(action), Some(encoded)) = (parts.get(2).copied(), parts.get(3).copied())
        && let Ok(bytes) = STANDARD.decode(encoded.as_bytes())
    {
        let text = String::from_utf8_lossy(&bytes).to_string();
        ctx.update(build_payload(&text, action)).await?;
    }
    Ok(())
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
