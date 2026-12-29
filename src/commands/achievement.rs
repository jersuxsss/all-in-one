use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::image::render_achievement;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{AMBER, MessagePayload, error_card};
use crate::util::truncate;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "achievement",
        about: "Generate an achievement unlocked card image for anything",
        usage: "/achievement text:<what you did> [title:<title>] [points:<100>]",
        example: "/achievement text:Sent 100 messages title:Chatterbox points:100",
        category: Category::QuickFun,
        options: vec![
            CommandOptionDef::text("text", "What was achieved", true),
            CommandOptionDef::text(
                "title",
                "Achievement title (default Achievement Unlocked)",
                false,
            ),
            CommandOptionDef::number("points", "Points to show (default 100)", false),
        ],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let text = ctx.arg_str("text").unwrap_or_default();
        if text.is_empty() {
            ctx.reply(MessagePayload::new().card(error_card(
                "What did you achieve?",
                "Try /achievement text:Sent 100 messages title:Chatterbox",
            )))
            .await?;
            return Ok(());
        }
        if text.chars().count() > 160 {
            ctx.reply(MessagePayload::new().card(error_card(
                "That's a bit too long",
                "Keep the achievement text under 160 characters.",
            )))
            .await?;
            return Ok(());
        }
        let title = ctx
            .arg_str("title")
            .unwrap_or_else(|| "Achievement Unlocked".to_string());
        if title.chars().count() > 40 {
            ctx.reply(MessagePayload::new().card(error_card(
                "That title is too long",
                "Keep the title under 40 characters.",
            )))
            .await?;
            return Ok(());
        }
        let points = ctx.arg_i64("points").unwrap_or(100).clamp(0, 1000);
        let (tier, badge, rarity) = match points {
            0..=49 => ("Bronze", "🥉", "Common"),
            50..=99 => ("Silver", "🥈", "Uncommon"),
            100..=249 => ("Gold", "🥇", "Rare"),
            250..=499 => ("Platinum", "💎", "Epic"),
            _ => ("Diamond", "🌟", "Legendary"),
        };
        let png = render_achievement(&title, &text, points);
        let card = Card::new("🏆 Achievement Unlocked")
            .text(truncate(&text, 200))
            .color(AMBER)
            .field("Title", title)
            .field("Description", truncate(&text, 200))
            .field("Points", format!("{points} pts"))
            .field("Tier", format!("{badge} {tier}"))
            .field("Rarity", rarity)
            .footer("All In One · achievements");
        let payload = MessagePayload::new()
            .card(card)
            .buttons(vec![Button::action("help:page:3", "ℹ️ Help")]);
        ctx.reply_with_image(payload, "achievement.png", png)
            .await?;
        Ok(())
    })
}
