use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{BLUE, BRAND, MessagePayload, error_card};
use crate::util::{human_time, snowflake_time, truncate};
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "serverinfo",
        about: "Show a rich overview of this server",
        usage: "/serverinfo",
        example: "/serverinfo",
        category: Category::Core,
        options: vec![],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let payload = build_payload(&ctx);
        ctx.reply(payload).await?;
        Ok(())
    })
}

fn build_payload(ctx: &Ctx) -> MessagePayload {
    let Some(server) = ctx.server.clone() else {
        return MessagePayload::new().card(error_card(
            "This only works in a server",
            "Run /serverinfo inside a server channel.",
        ));
    };
    let total_members = server.members.len();
    let online = server
        .members
        .iter()
        .filter(|m| m.presence == "online")
        .count();
    let text_channels: Vec<String> = server
        .channels
        .iter()
        .filter(|c| c.kind == "text")
        .map(|c| format!("#{}", c.name))
        .collect();
    let voice_channels: Vec<String> = server
        .channels
        .iter()
        .filter(|c| c.kind == "voice")
        .map(|c| c.name.clone())
        .collect();
    let announcement_channels: Vec<String> = server
        .channels
        .iter()
        .filter(|c| c.kind == "announcement")
        .map(|c| format!("#{}", c.name))
        .collect();
    let categories: Vec<String> = server
        .channels
        .iter()
        .filter(|c| c.kind == "category")
        .map(|c| c.name.clone())
        .collect();
    let forum_channels = server.channels.iter().filter(|c| c.kind == "forum").count();
    let stage_channels = server.channels.iter().filter(|c| c.kind == "stage").count();
    let thread_channels = server
        .channels
        .iter()
        .filter(|c| c.kind == "thread")
        .count();
    let mut roles: Vec<_> = server
        .roles
        .iter()
        .filter(|r| r.position > 0 && !r.name.eq_ignore_ascii_case("everyone"))
        .collect();
    roles.sort_by_key(|r| std::cmp::Reverse(r.position));
    let role_names: Vec<String> = roles.iter().map(|r| r.name.clone()).collect();
    let owner = server
        .member(&server.owner_id)
        .map(|m| m.user.display_name())
        .unwrap_or_else(|| server.owner_id.clone());
    let created = snowflake_time(&server.id)
        .map(human_time)
        .unwrap_or_else(|| "Unknown".to_string());
    let bots = server.members.iter().filter(|m| m.user.bot).count();
    let humans = total_members - bots;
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
    let offline = total_members.saturating_sub(online + idle + dnd);

    let overview = Card::new(format!("🏠 {}", server.name))
        .text(if server.about.trim().is_empty() {
            "No description set.".to_string()
        } else {
            truncate(&server.about, 300)
        })
        .color(BRAND)
        .field("Owner", owner)
        .field("Created", created)
        .field(
            "Members",
            format!("{total_members} total · {humans} humans · {bots} bots"),
        )
        .field(
            "Presence",
            format!("{online} online · {idle} idle · {dnd} dnd · {offline} offline"),
        )
        .field(
            "Channels",
            format!(
                "{} text · {} voice · {} announcement · {} categories · {} threads",
                text_channels.len(),
                voice_channels.len(),
                announcement_channels.len(),
                categories.len(),
                thread_channels
            ),
        )
        .field(
            "Other channels",
            format!("{forum_channels} forum · {stage_channels} stage"),
        )
        .field("Roles", role_names.len().to_string())
        .field("Server ID", &server.id)
        .footer("All In One · server insights");

    let mut members_sorted: Vec<_> = server.members.iter().collect();
    members_sorted.sort_by(|a, b| {
        let rank = |p: &str| match p {
            "online" => 0,
            "idle" => 1,
            "dnd" => 2,
            _ => 3,
        };
        rank(&a.presence)
            .cmp(&rank(&b.presence))
            .then_with(|| a.user.display_name().cmp(&b.user.display_name()))
    });
    let member_list: Vec<String> = members_sorted
        .iter()
        .take(12)
        .map(|m| {
            let dot = match m.presence.as_str() {
                "online" => "🟢",
                "idle" => "🟡",
                "dnd" => "🔴",
                _ => "⚫",
            };
            format!("{dot} {}", m.user.display_name())
        })
        .collect();

    let breakdown = Card::new("📊 Server breakdown")
        .text("A quick look at the channels, roles and people that make up this server.")
        .color(BLUE)
        .field(
            "Text channels",
            if text_channels.is_empty() {
                "None".to_string()
            } else {
                truncate(&text_channels.join(", "), 300)
            },
        )
        .field(
            "Voice channels",
            if voice_channels.is_empty() {
                "None".to_string()
            } else {
                truncate(&voice_channels.join(", "), 300)
            },
        )
        .field(
            "Announcement channels",
            if announcement_channels.is_empty() {
                "None".to_string()
            } else {
                truncate(&announcement_channels.join(", "), 300)
            },
        )
        .field(
            "Categories",
            if categories.is_empty() {
                "None".to_string()
            } else {
                truncate(&categories.join(", "), 300)
            },
        )
        .field(
            "Top roles",
            if role_names.is_empty() {
                "None".to_string()
            } else {
                truncate(
                    &role_names
                        .iter()
                        .take(10)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", "),
                    300,
                )
            },
        )
        .field(
            "Members",
            if member_list.is_empty() {
                "None".to_string()
            } else {
                member_list.join(" · ")
            },
        )
        .footer("All In One · server insights");

    MessagePayload::new()
        .cards(vec![overview, breakdown])
        .buttons(vec![
            Button::action("serverinfo:refresh", "🔄 Refresh"),
            Button::action("roles:refresh", "🎭 Roles"),
            Button::action("members:refresh:all", "👥 Members"),
            Button::action("help:page:0", "ℹ️ Help"),
        ])
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    if ctx.interaction.name == "serverinfo:refresh" {
        ctx.update(build_payload(&ctx)).await?;
    }
    Ok(())
}
