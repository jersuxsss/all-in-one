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
        name: "base64",
        about: "Encode text to Base64 or decode Base64 back to text",
        usage: "/base64 text:<text> [action:<encode|decode>]",
        example: "/base64 text:Hello Matador action:encode",
        category: Category::Tools,
        options: vec![
            CommandOptionDef::text("text", "The text to encode or decode", true),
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

fn looks_base64(text: &str) -> bool {
    let cleaned: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.len() < 4 || !cleaned.len().is_multiple_of(4) {
        return false;
    }
    if !cleaned
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '=')
    {
        return false;
    }
    STANDARD
        .decode(cleaned.as_bytes())
        .map(|bytes| std::str::from_utf8(&bytes).is_ok())
        .unwrap_or(false)
}

fn build_payload(text: &str, action: &str) -> MessagePayload {
    let help = Button::action("help:page:1", "ℹ️ Help");
    if text.is_empty() {
        return MessagePayload::new()
            .card(
                error_card(
                    "What should I convert?",
                    "Try /base64 text:Hello Matador action:encode",
                )
                .field("Actions", "encode · decode (auto-detected when omitted)"),
            )
            .buttons(vec![help]);
    }
    let result: Result<String, String> = match action {
        "encode" => {
            if text.chars().count() > 2000 {
                Err("Keep the text under 2000 characters.".to_string())
            } else {
                Ok(STANDARD.encode(text.as_bytes()))
            }
        }
        "decode" => STANDARD
            .decode(text.as_bytes())
            .map(|bytes| String::from_utf8_lossy(&bytes).to_string())
            .map_err(|_| "That doesn't look like valid Base64.".to_string()),
        _ => Err("Action must be encode or decode.".to_string()),
    };
    match result {
        Ok(output) => {
            let card = Card::new("🔤 Base64")
                .text(format!("{} → {}", action, truncate(&output, 200)))
                .color(TEAL)
                .field("Action", action)
                .field("Input", truncate(text, 300))
                .field("Output", truncate(&output, 800))
                .field("Input length", text.chars().count().to_string())
                .field("Output length", output.chars().count().to_string())
                .field("Input bytes", text.len().to_string())
                .footer("All In One · base64");
            let mut buttons = Vec::new();
            let (next_action, next_text) = if action == "encode" {
                ("decode", output.clone())
            } else {
                ("encode", STANDARD.encode(output.as_bytes()))
            };
            if next_text.len() <= 80 && !next_text.contains(':') {
                buttons.push(Button::action(
                    format!("base64:run:{next_action}:{next_text}"),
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
        Err(msg) => MessagePayload::new()
            .card(error_card("🔤 Base64", msg))
            .buttons(vec![help]),
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let text = ctx.arg_str("text").unwrap_or_default();
        let action = ctx
            .arg_str("action")
            .map(|a| a.to_lowercase())
            .unwrap_or_else(|| {
                if looks_base64(&text) {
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
    use super::looks_base64;

    #[test]
    fn detects_base64() {
        assert!(looks_base64("SGVsbG8gTWF0YWRvcg=="));
        assert!(!looks_base64("Hello Matador"));
        assert!(!looks_base64("abc"));
        assert!(!looks_base64("!!!!"));
    }
}
