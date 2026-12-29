use crate::bot::Bot;
use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::store::Reminder;
use crate::ui::{AMBER, GRAY, GREEN, MessagePayload, error_card};
use crate::util::{format_duration, human_ts, parse_duration, short_id, truncate};
use anyhow::Result;
use chrono::Utc;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "remind",
        about: "Set a reminder and get pinged when it's time",
        usage: "/remind when:<10m> what:<text>",
        example: "/remind when:10m what:Check the oven",
        category: Category::Productivity,
        options: vec![
            CommandOptionDef::text("when", "When to remind you: 30s, 10m, 2h, 1d, 1h30m", true),
            CommandOptionDef::text("what", "What should I remind you about?", true),
        ],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let when = ctx.arg_str("when").unwrap_or_default();
        let what = ctx.arg_str("what").unwrap_or_default();
        let secs = match parse_duration(&when) {
            Some(secs) if (5..=30 * 86_400).contains(&secs) => secs,
            _ => {
                ctx.reply_private(
                    MessagePayload::new().card(error_card(
                        "I couldn't read that time",
                        "Use a duration like 30s, 10m, 2h, 1d or 1h30m (between 5 seconds and 30 days).",
                    )),
                )
                .await?;
                return Ok(());
            }
        };
        if what.is_empty() {
            ctx.reply_private(MessagePayload::new().card(error_card(
                "What should I remind you about?",
                "Try /remind when:10m what:Check the oven",
            )))
            .await?;
            return Ok(());
        }
        let channel_id = match ctx
            .interaction
            .channel_id
            .clone()
            .or_else(|| ctx.channel.as_ref().map(|c| c.id.clone()))
        {
            Some(id) => id,
            None => {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "No channel found",
                    "Reminders have to be set inside a channel.",
                )))
                .await?;
                return Ok(());
            }
        };
        let now = Utc::now().timestamp();
        let mut id = short_id();
        while ctx.bot.db.get_reminder(&id).await?.is_some() {
            id = short_id();
        }
        let reminder = Reminder {
            id: id.clone(),
            user_id: ctx.user.id.clone(),
            username: ctx.user.handle(),
            channel_id: channel_id.clone(),
            server_id: ctx
                .interaction
                .server_id
                .clone()
                .or_else(|| ctx.server.as_ref().map(|s| s.id.clone())),
            text: what.clone(),
            due_at: now + secs,
            created_at: now,
            status: "pending".to_string(),
            attempts: 0,
        };
        ctx.bot.db.insert_reminder(&reminder).await?;
        let _ = ctx.bot.db.bump_stat("reminders_set", 1).await;

        let channel_label = ctx
            .channel
            .as_ref()
            .map(|c| format!("#{}", c.name))
            .unwrap_or_else(|| channel_id.clone());
        let card = Card::new("⏰ Reminder set")
            .text(truncate(&what, 300))
            .color(AMBER)
            .field(
                "When",
                format!(
                    "{} (in {})",
                    human_ts(reminder.due_at),
                    format_duration(secs)
                ),
            )
            .field("Channel", channel_label)
            .field("Status", "Pending")
            .field("ID", &id)
            .footer("All In One · reminders");
        let payload = MessagePayload::new().card(card).buttons(vec![
            Button::action(format!("remind:snooze:{id}:10"), "😴 Snooze 10m"),
            Button::action(format!("remind:snooze:{id}:60"), "😴 Snooze 1h"),
            Button::action(format!("remind:cancel:{id}"), "🗑️ Cancel"),
            Button::action("help:page:4", "ℹ️ Help"),
        ]);
        ctx.reply_private(payload).await?;
        Ok(())
    })
}

pub async fn run(bot: Arc<Bot>) {
    let mut ticker = tokio::time::interval(Duration::from_secs(5));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        ticker.tick().await;
        let now = Utc::now().timestamp();
        let due = match bot.db.due_reminders(now).await {
            Ok(due) => due,
            Err(err) => {
                tracing::warn!("could not query due reminders: {err:#}");
                continue;
            }
        };
        for mut reminder in due {
            let payload = MessagePayload::new()
                .content(format!(
                    "⏰ @{} reminder: {}",
                    reminder.username, reminder.text
                ))
                .card(
                    Card::new("⏰ Reminder")
                        .text(truncate(&reminder.text, 300))
                        .color(AMBER)
                        .field("Set", human_ts(reminder.created_at))
                        .field("Due", human_ts(reminder.due_at))
                        .field("Status", "Due now")
                        .field("ID", &reminder.id)
                        .footer("All In One · reminders"),
                )
                .buttons(vec![
                    Button::primary(format!("remind:done:{}", reminder.id), "✅ Done"),
                    Button::action(format!("remind:snooze:{}:10", reminder.id), "😴 Snooze 10m"),
                    Button::action(format!("remind:snooze:{}:60", reminder.id), "😴 Snooze 1h"),
                    Button::action("help:page:4", "ℹ️ Help"),
                ]);
            match bot.api.send_message(&reminder.channel_id, &payload).await {
                Ok(_) => {
                    reminder.status = "fired".to_string();
                    let _ = bot.db.bump_stat("messages_sent", 1).await;
                }
                Err(err) => {
                    tracing::warn!("could not deliver reminder {}: {err:#}", reminder.id);
                    reminder.attempts += 1;
                    if reminder.attempts >= 5 {
                        reminder.status = "done".to_string();
                    }
                }
            }
            if let Err(err) = bot.db.update_reminder(&reminder).await {
                tracing::warn!("could not update reminder {}: {err:#}", reminder.id);
            }
        }
        let cutoff = now - 7 * 86_400;
        if let Err(err) = bot.db.prune_reminders(cutoff).await {
            tracing::warn!("could not prune reminders: {err:#}");
        }
    }
}

fn status_card(title: &str, text: &str, color: &str, reminder: &Reminder) -> MessagePayload {
    let card = Card::new(title)
        .text(truncate(text, 300))
        .color(color)
        .field("When", human_ts(reminder.due_at))
        .field("Status", reminder.status.clone())
        .field("Created", human_ts(reminder.created_at))
        .field("ID", &reminder.id)
        .footer("All In One · reminders");
    MessagePayload::new()
        .card(card)
        .buttons(vec![Button::action("help:page:4", "ℹ️ Help")])
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    let action = parts.get(1).copied().unwrap_or("");
    let id = parts.get(2).copied().unwrap_or("");
    let Some(mut reminder) = ctx.bot.db.get_reminder(id).await? else {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "Reminder not found",
            "This reminder no longer exists.",
        )))
        .await?;
        return Ok(());
    };
    if reminder.user_id != ctx.user.id {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "That reminder isn't yours",
            "Only the person who set it can change it.",
        )))
        .await?;
        return Ok(());
    }
    match action {
        "cancel" => {
            if reminder.status != "pending" {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "This reminder is already closed",
                    "It was cancelled, delivered or marked as done.",
                )))
                .await?;
                return Ok(());
            }
            reminder.status = "cancelled".to_string();
            ctx.bot.db.update_reminder(&reminder).await?;
            ctx.update(status_card(
                "🗑️ Reminder cancelled",
                &reminder.text,
                GRAY,
                &reminder,
            ))
            .await?;
        }
        "snooze" => {
            let mins: i64 = parts
                .get(3)
                .and_then(|p| p.parse().ok())
                .unwrap_or(10)
                .clamp(1, 1440);
            if reminder.status == "cancelled" || reminder.status == "done" {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "This reminder is already closed",
                    "Set a new one with /remind.",
                )))
                .await?;
                return Ok(());
            }
            reminder.due_at = Utc::now().timestamp() + mins * 60;
            reminder.status = "pending".to_string();
            reminder.attempts = 0;
            ctx.bot.db.update_reminder(&reminder).await?;
            ctx.update(status_card(
                "😴 Reminder snoozed",
                &format!(
                    "{} — I'll remind you again in {}.",
                    reminder.text,
                    format_duration(mins * 60)
                ),
                AMBER,
                &reminder,
            ))
            .await?;
        }
        "done" => {
            reminder.status = "done".to_string();
            ctx.bot.db.update_reminder(&reminder).await?;
            ctx.update(status_card(
                "✅ Reminder done",
                &reminder.text,
                GREEN,
                &reminder,
            ))
            .await?;
        }
        _ => {}
    }
    Ok(())
}
