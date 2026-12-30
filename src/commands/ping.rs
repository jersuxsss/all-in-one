use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{AMBER, GREEN, MessagePayload, RED};
use crate::util::format_duration;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;
use std::time::Instant;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "ping",
        about: "Check All In One's latency, uptime and gateway health",
        usage: "/ping",
        example: "/ping",
        category: Category::Core,
        options: vec![],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let payload = build_payload(&ctx).await;
        ctx.reply(payload).await?;
        Ok(())
    })
}

async fn build_payload(ctx: &Ctx) -> MessagePayload {
    let started = Instant::now();
    let probe = ctx.bot.api.get_bot().await;
    let api_ms = started.elapsed().as_millis();
    let (color, text) = match &probe {
        Ok(_) if api_ms < 300 => (GREEN, "All In One is online and responding fast."),
        Ok(_) if api_ms < 800 => (AMBER, "All In One is online, with a little latency."),
        Ok(_) => (RED, "All In One is online, but the API is slow right now."),
        Err(_) => (RED, "The API probe failed — All In One will keep trying."),
    };
    let gw = ctx.bot.gateway.read().await.clone();
    let connection = if gw.connected {
        match gw.last_event_at {
            Some(at) => format!(
                "Online · last event {} ago",
                format_duration(at.elapsed().as_secs() as i64)
            ),
            None => "Online".to_string(),
        }
    } else {
        "Reconnecting…".to_string()
    };
    let uptime = ctx.bot.started_at.elapsed().as_secs() as i64;
    let stats = ctx.bot.db.all_stats().await.unwrap_or_default();
    let stat = |key: &str| stats.get(key).copied().unwrap_or(0).to_string();
    let servers = ctx.bot.servers.read().await.len();
    let counts = ctx.bot.db.table_counts().await.unwrap_or_default();
    let count = |table: &str| counts.get(table).copied().unwrap_or(0).to_string();
    let last_frame = gw
        .last_frame_at
        .map(|at| format!("{} ago", format_duration(at.elapsed().as_secs() as i64)))
        .unwrap_or_else(|| "—".to_string());
    let shard = ctx
        .bot
        .config
        .shard
        .clone()
        .unwrap_or_else(|| "0 (default)".to_string());
    let site = ctx.bot.site_config().await;
    let public_url = site.bot.public_url.trim().to_string();
    let mut card = Card::new("🏓 Pong!")
        .text(text)
        .color(color)
        .field(
            "API latency",
            match &probe {
                Ok(_) => format!("{api_ms} ms"),
                Err(_) => "unreachable".to_string(),
            },
        )
        .field("Connection", connection)
        .field("Last frame", last_frame)
        .field("Reconnects", gw.reconnects.to_string())
        .field("Shard", shard)
        .field("Servers", servers.to_string())
        .field("Uptime", format_duration(uptime))
        .field("Active reminders", count("reminders"))
        .field("Polls", count("polls"))
        .field("Notes", count("notes"))
        .field("To-dos", count("todos"))
        .field("Commands served", stat("commands_run"))
        .field("Interactions", stat("interactions"))
        .field("Messages sent", stat("messages_sent"))
        .field("Version", env!("CARGO_PKG_VERSION"))
        .footer("All In One · diagnostics");
    if !public_url.is_empty() {
        card = card.field("Web", &public_url);
    }
    let mut buttons = vec![
        Button::action("ping:refresh", "🔄 Refresh"),
        Button::action("stats:refresh", "📊 Stats"),
        Button::action("help:page:0", "ℹ️ Help"),
    ];
    if !public_url.is_empty() {
        buttons.push(Button::link("🌐 Web", &public_url));
    }
    MessagePayload::new().card(card).buttons(buttons)
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    if ctx.interaction.name == "ping:refresh" {
        ctx.update(build_payload(&ctx).await).await?;
    }
    Ok(())
}
