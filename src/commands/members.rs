use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{BLUE, MessagePayload, error_card};
use crate::util::truncate;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "members",
        about: "List server members by presence, with filters",
        usage: "/members [filter:<all|online|offline|bots|humans>]",
        example: "/members filter:online",
        category: Category::Core,
        options: vec![
            CommandOptionDef::text(
                "filter",
                "Filter: all, online, offline, bots or humans",
                false,
            )
            .with_choices(&["all", "online", "offline", "bots", "humans"]),
        ],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let filter = ctx
            .arg_str("filter")
            .unwrap_or_else(|| "all".to_string())
            .to_lowercase();
        let payload = build_payload(&ctx, &filter);
        ctx.reply(payload).await?;
        Ok(())
    })
}

fn rank(presence: &str) -> u8 {
    match presence {
        "online" => 0,
        "idle" => 1,
        "dnd" => 2,
        _ => 3,
    }
}

fn build_payload(ctx: &Ctx, filter: &str) -> MessagePayload {
    let Some(server) = ctx.server.clone() else {
        return MessagePayload::new().card(error_card(
            "This only works in a server",
            "Run /members inside a server channel.",
        ));
    };
    let filter = match filter {
        "online" | "offline" | "bots" | "humans" => filter,
        _ => "all",
    };
    let mut members: Vec<_> = server
        .members
        .iter()
        .filter(|m| match filter {
            "online" => matches!(m.presence.as_str(), "online" | "idle" | "dnd"),
            "offline" => !matches!(m.presence.as_str(), "online" | "idle" | "dnd"),
            "bots" => m.user.bot,
            "humans" => !m.user.bot,
            _ => true,
        })
        .collect();
    members.sort_by(|a, b| {
        rank(&a.presence).cmp(&rank(&b.presence)).then_with(|| {
            a.user
                .display_name()
                .to_lowercase()
                .cmp(&b.user.display_name().to_lowercase())
        })
    });
    let online = server
        .members
        .iter()
        .filter(|m| m.presence == "online")
        .count();
    let idle = server
        .members
        .iter()
        .filter(|m| m.presence == "idle")
        .count();
    let dnd = server
        .members
        .iter()
        .filter(|m| m.presence == "dnd")
        .count();
    let offline = server.members.len().saturating_sub(online + idle + dnd);
    let mut card = Card::new(format!("👥 Members · {}", server.name))
        .text(format!(
            "Showing {} of {} member(s) · filter: {}\n🟢 {online} online · 🟡 {idle} idle · 🔴 {dnd} dnd · ⚫ {offline} offline",
            members.len().min(20),
            server.members.len(),
            filter
        ))
        .color(BLUE);
    if members.is_empty() {
        card = card.field("Members", "Nobody matches that filter.");
    }
    for member in members.iter().take(20) {
        let dot = match member.presence.as_str() {
            "online" => "🟢",
            "idle" => "🟡",
            "dnd" => "🔴",
            _ => "⚫",
        };
        let presence = if member.presence.is_empty() {
            "offline"
        } else {
            member.presence.as_str()
        };
        let mut value = format!("@{} · {}", member.user.handle(), presence);
        if member.user.bot {
            value.push_str(" · bot");
        }
        card = card.field(
            format!("{dot} {}", truncate(&member.user.display_name(), 40)),
            value,
        );
    }
    card = card.footer("All In One · members");
    MessagePayload::new().card(card).buttons(vec![
        Button::action("members:refresh:all", "All"),
        Button::action("members:refresh:online", "🟢 Online"),
        Button::action("members:refresh:offline", "⚫ Offline"),
        Button::action("members:refresh:bots", "🤖 Bots"),
        Button::action("members:refresh:humans", "👤 Humans"),
        Button::action(format!("members:refresh:{filter}"), "🔄 Refresh"),
        Button::action("help:page:0", "ℹ️ Help"),
    ])
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    if parts.get(1).copied() == Some("refresh") {
        let filter = parts.get(2).copied().unwrap_or("all");
        ctx.update(build_payload(&ctx, filter)).await?;
    }
    Ok(())
}
