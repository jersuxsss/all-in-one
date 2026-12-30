use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{BRAND, MessagePayload, error_card};
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "website",
        about: "Official All In One website, dashboard and links",
        usage: "/website",
        example: "/website",
        category: Category::Core,
        options: vec![],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let site = ctx.bot.site_config().await;
        let public_url = site.bot.public_url.trim().trim_end_matches('/').to_string();
        let github = site.bot.github_url.trim().to_string();
        let support = ctx.bot.support_url().await;
        if public_url.is_empty() {
            ctx.reply(MessagePayload::new().card(error_card(
                "Website not configured",
                "The public site URL is not configured yet. Ask the owner to set it in the dashboard.",
            )))
            .await?;
            return Ok(());
        }
        let dashboard = format!("{public_url}/dashboard");
        let mut card = Card::new(format!("🌐 {}", site.site.site_name))
            .text("The official home of All In One: live status, the full command deck, support and the web dashboard where server owners configure verification, welcome messages, tickets and commands.")
            .color(BRAND)
            .field("Website", &public_url)
            .field("Dashboard", &dashboard);
        if !github.is_empty() {
            card = card.field("GitHub", &github);
        }
        card = card.field("Support", &support).footer("All In One · links");
        let mut buttons = vec![
            Button::link("🌐 Website", &public_url),
            Button::link("🎛️ Dashboard", &dashboard),
        ];
        if !github.is_empty() {
            buttons.push(Button::link("⭐ GitHub", &github));
        }
        ctx.reply(MessagePayload::new().card(card).buttons(buttons))
            .await?;
        Ok(())
    })
}
