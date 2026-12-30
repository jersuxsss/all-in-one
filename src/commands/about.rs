use crate::commands::{Category, CommandSpec, all};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{BRAND, MessagePayload};
use crate::util::format_duration;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "about",
        about: "Everything about All In One: version, uptime and invite link",
        usage: "/about",
        example: "/about",
        category: Category::Core,
        options: vec![],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let uptime = ctx.bot.started_at.elapsed().as_secs() as i64;
        let servers = ctx.bot.servers.read().await.len();
        let support_url = ctx.bot.support_url().await;
        let github = ctx.bot.github_url().await;
        let site = ctx.bot.site_config().await;
        let server_config = match ctx.server.as_ref() {
            Some(server) => ctx.bot.server_config(&server.id).await,
            None => crate::siteconfig::ServerConfig::default(),
        };
        let enabled = all()
            .into_iter()
            .filter(|spec| !server_config.merged_disabled(&site, spec.name))
            .count();
        let public_url = site.bot.public_url.clone();
        let mut card = Card::new("✨ About All In One")
            .text("All In One is your all-in-one companion for Matador: server insights, profiles, calculators, converters, games, live polls, reminders, notes, images and live lookups — everything you need in one polished bot.")
            .color(BRAND)
            .field("Version", env!("CARGO_PKG_VERSION"))
            .field("Commands", enabled.to_string())
            .field("Uptime", format_duration(uptime))
            .field("Servers", servers.to_string())
            .field("Support server", &support_url)
            .field("GitHub", &github);
        if !public_url.is_empty() {
            card = card.field("Web", &public_url);
        }
        card = card
            .field("License", "MIT")
            .field("Author", "Iker (jersuxs)")
            .field("Invite", ctx.bot.invite_url())
            .footer("All In One · made for Matador");
        let mut buttons = vec![
            Button::action("help:page:0", "📚 Help"),
            Button::link("➕ Invite All In One", ctx.bot.invite_url()),
            Button::link("🆘 Support server", &support_url),
            Button::link("⭐ GitHub", &github),
        ];
        if !public_url.is_empty() {
            buttons.push(Button::link("🌐 Web", &public_url));
        }
        ctx.reply(MessagePayload::new().card(card).buttons(buttons))
            .await?;
        Ok(())
    })
}
