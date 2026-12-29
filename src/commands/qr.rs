use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::image::render_qr;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, TEAL, error_card};
use crate::util::truncate;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "qr",
        about: "Turn any text or link into a scannable QR code image",
        usage: "/qr text:<text> [label:<caption>]",
        example: "/qr text:https://matador.chat label:Matador",
        category: Category::Tools,
        options: vec![
            CommandOptionDef::text("text", "Text or URL to encode in the QR code", true),
            CommandOptionDef::text("label", "Caption shown under the QR code", false),
        ],
        handler,
    }
}

fn content_kind(text: &str) -> &'static str {
    let trimmed = text.trim();
    let lower = trimmed.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        "Link"
    } else if lower.starts_with("mailto:") || (trimmed.contains('@') && trimmed.contains('.')) {
        "Email"
    } else if lower.starts_with("tel:") {
        "Phone"
    } else if lower.starts_with("wifi:") {
        "Wi-Fi"
    } else if trimmed.chars().all(|c| c.is_ascii_digit()) {
        "Number"
    } else {
        "Text"
    }
}

fn is_link(text: &str) -> bool {
    let lower = text.trim().to_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://")) && !text.trim().contains(' ')
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let text = ctx.arg_str("text").unwrap_or_default();
        if text.is_empty() {
            ctx.reply(MessagePayload::new().card(error_card(
                "What should the QR code contain?",
                "Try /qr text:https://matador.chat label:Matador",
            )))
            .await?;
            return Ok(());
        }
        if text.chars().count() > 1200 {
            ctx.reply(MessagePayload::new().card(error_card(
                "That's too much text for a QR code",
                "Keep it under 1200 characters so it stays easy to scan.",
            )))
            .await?;
            return Ok(());
        }
        let label = ctx.arg_str("label").unwrap_or_default();
        let png = render_qr(&text, &label);
        let kind = content_kind(&text);
        let card = Card::new("🔳 QR Code")
            .text(format!("Scan to open: {}", truncate(&text, 140)))
            .color(TEAL)
            .field("Content", truncate(&text, 300))
            .field("Type", kind)
            .field("Characters", text.chars().count().to_string())
            .field(
                "Label",
                if label.is_empty() {
                    "—".to_string()
                } else {
                    truncate(&label, 80)
                },
            )
            .footer("All In One · QR codes");
        let mut buttons = Vec::new();
        if is_link(&text) {
            buttons.push(Button::link("🌐 Open link", text.trim().to_string()));
        }
        buttons.push(Button::action("help:page:1", "ℹ️ Help"));
        let payload = MessagePayload::new().card(card).buttons(buttons);
        ctx.reply_with_image(payload, "qr-code.png", png).await?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::{content_kind, is_link};

    #[test]
    fn classifies_qr_content() {
        assert_eq!(content_kind("https://matador.chat"), "Link");
        assert_eq!(content_kind("me@example.com"), "Email");
        assert_eq!(content_kind("12345"), "Number");
        assert_eq!(content_kind("hello world"), "Text");
        assert!(is_link("https://matador.chat"));
        assert!(!is_link("https://matador.chat has spaces"));
    }
}
