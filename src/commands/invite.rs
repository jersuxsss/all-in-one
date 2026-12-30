use crate::commands::{Category, CommandSpec, all};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{BRAND, MessagePayload};
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "invite",
        about: "Get the invite link to add All In One to a server",
        usage: "/invite",
        example: "/invite",
        category: Category::Core,
        options: vec![],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let url = ctx.bot.invite_url();
        let support_url = ctx.bot.support_url().await;
        let site = ctx.bot.site_config().await;
        let public_url = site.bot.public_url.trim().trim_end_matches('/').to_string();
        let mut card = Card::new("➕ Invite All In One")
            .text(format!(
                "Add All In One to your server and unlock {} commands — insights, tools, games, polls, reminders and more.",
                all().len()
            ))
            .color(BRAND)
            .field("Invite link", &url)
            .field("Support server", &support_url)
            .field("Scopes", "bot, commands")
            .field("Permissions", "3665020")
            .field(
                "Permissions include",
                "View channels, send messages, embed links, attach files, read history and manage messages",
            )
            .footer("All In One · invite");
        if !public_url.is_empty() {
            card = card.field("Website", &public_url);
            card = card.field("Dashboard", format!("{public_url}/dashboard"));
        }
        let mut buttons = vec![
            Button::link("➕ Open invite link", url),
            Button::link("🆘 Support server", &support_url),
            Button::action("help:page:0", "ℹ️ Help"),
        ];
        if !public_url.is_empty() {
            buttons.push(Button::link("🌐 Website", &public_url));
        }
        ctx.reply(MessagePayload::new().card(card).buttons(buttons))
            .await?;
        Ok(())
    })
}
