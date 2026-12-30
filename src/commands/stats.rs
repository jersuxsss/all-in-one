use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{BLUE, MessagePayload};
use crate::util::format_duration;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "stats",
        about: "See All In One's usage statistics and top commands",
        usage: "/stats",
        example: "/stats",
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
    let stats = ctx.bot.db.all_stats().await.unwrap_or_default();
    let counts = ctx.bot.db.table_counts().await.unwrap_or_default();
    let top = ctx.bot.db.top_commands(8).await.unwrap_or_default();
    let (game_wins, game_losses, game_ties) = ctx.bot.db.game_totals().await.unwrap_or((0, 0, 0));
    let wyr_votes = ctx.bot.db.wyr_total().await.unwrap_or(0);
    let stat = |key: &str| stats.get(key).copied().unwrap_or(0).to_string();
    let count = |table: &str| counts.get(table).copied().unwrap_or(0).to_string();
    let uptime = ctx.bot.started_at.elapsed().as_secs() as i64;
    let servers = ctx.bot.servers.read().await.len();
    let site = ctx.bot.site_config().await;
    let server_config = match ctx.server.as_ref() {
        Some(server) => ctx.bot.server_config(&server.id).await,
        None => crate::siteconfig::ServerConfig::default(),
    };
    let enabled_commands = crate::commands::all()
        .into_iter()
        .filter(|spec| !server_config.merged_disabled(&site, spec.name))
        .count();
    let top_text = if top.is_empty() {
        "No commands yet".to_string()
    } else {
        top.iter()
            .map(|(command, count)| format!("/{command} × {count}"))
            .collect::<Vec<_>>()
            .join(" · ")
    };
    let public_url = site.bot.public_url.trim().to_string();
    let mut card = Card::new("📈 All In One Stats")
        .text("Live usage numbers for All In One.")
        .color(BLUE)
        .field("Uptime", format_duration(uptime))
        .field("Servers", servers.to_string())
        .field("Commands available", enabled_commands.to_string())
        .field("Commands run", stat("commands_run"))
        .field("Interactions", stat("interactions"))
        .field("Messages sent", stat("messages_sent"))
        .field("Polls stored", count("polls"))
        .field("Polls created", stat("polls_created"))
        .field("Reminders stored", count("reminders"))
        .field("Reminders set", stat("reminders_set"))
        .field("Notes stored", count("notes"))
        .field("Notes created", stat("notes_created"))
        .field("To-dos stored", count("todos"))
        .field("Trivia players", count("trivia_scores"))
        .field("Trivia answers", stat("trivia_answered"))
        .field("RPS players", count("rps_stats"))
        .field("RPS games", stat("rps_games"))
        .field("Game players", count("game_stats"))
        .field("Game wins", game_wins.to_string())
        .field("Game losses", game_losses.to_string())
        .field("Game ties", game_ties.to_string())
        .field("Would You Rather votes", wyr_votes.to_string())
        .field("Top commands", top_text)
        .footer("All In One · stats");
    if !public_url.is_empty() {
        card = card.field("Web", &public_url);
    }
    let mut buttons = vec![
        Button::action("stats:refresh", "🔄 Refresh"),
        Button::action("leaderboard:trivia", "🏆 Leaderboard"),
        Button::action("help:page:0", "ℹ️ Help"),
    ];
    if !public_url.is_empty() {
        buttons.push(Button::link("🌐 Web", &public_url));
    }
    MessagePayload::new().card(card).buttons(buttons)
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    if ctx.interaction.name == "stats:refresh" {
        ctx.update(build_payload(&ctx).await).await?;
    }
    Ok(())
}
