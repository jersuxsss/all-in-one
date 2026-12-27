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
        let card = Card::new("🔳 QR Code")
            .text(format!("Scan to open: {}", truncate(&text, 140)))
            .color(TEAL)
            .field("Content", truncate(&text, 300))
            .field(
                "Label",
                if label.is_empty() {
                    "—".to_string()
                } else {
                    truncate(&label, 80)
                },
            )
            .footer("All In One · QR codes");
        let payload = MessagePayload::new()
            .card(card)
            .buttons(vec![Button::action("help:page:1", "ℹ️ Help")]);
        ctx.reply_with_image(payload, "qr-code.png", png).await?;
        Ok(())
    })
}
