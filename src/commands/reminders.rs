use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{AMBER, MessagePayload, error_card};
use crate::util::{human_ts, truncate};
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "reminders",
        about: "List your pending reminders and cancel them",
        usage: "/reminders",
        example: "/reminders",
        category: Category::Productivity,
        options: vec![],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let payload = build_payload(&ctx).await;
        ctx.reply_private(payload).await?;
        Ok(())
    })
}

async fn build_payload(ctx: &Ctx) -> MessagePayload {
    let reminders = ctx
        .bot
        .db
        .pending_reminders(&ctx.user.id)
        .await
        .unwrap_or_default();
    if reminders.is_empty() {
        let card = Card::new("⏰ Your reminders")
            .text(
                "You have no pending reminders. Set one with /remind when:10m what:Check the oven",
            )
            .color(AMBER)
            .field("Pending", "0")
            .footer("All In One · reminders");
        return MessagePayload::new().card(card).buttons(vec![
            Button::action("reminders:refresh", "🔄 Refresh"),
            Button::action("help:page:4", "ℹ️ Help"),
        ]);
    }
    let mut card = Card::new("⏰ Your reminders")
        .text(format!(
            "{} pending reminder{} — tap a button to cancel one.",
            reminders.len(),
            if reminders.len() == 1 { "" } else { "s" }
        ))
        .color(AMBER)
        .field("Pending", reminders.len().to_string())
        .field(
            "Next up",
            format!(
                "{} · {}",
                human_ts(reminders[0].due_at),
                truncate(&reminders[0].text, 60)
            ),
        );
    for reminder in reminders.iter().take(10) {
        card = card.field(
            format!("⏰ {}", human_ts(reminder.due_at)),
            format!("{} · #{}", truncate(&reminder.text, 80), reminder.id),
        );
    }
    card = card.footer("All In One · reminders");
    let mut buttons: Vec<Button> = reminders
        .iter()
        .take(7)
        .map(|reminder| {
            Button::action(
                format!("reminders:cancel:{}", reminder.id),
                format!("🗑️ Cancel #{}", reminder.id),
            )
        })
        .collect();
    buttons.push(Button::action("reminders:refresh", "🔄 Refresh"));
    buttons.push(Button::action("help:page:4", "ℹ️ Help"));
    MessagePayload::new().card(card).buttons(buttons)
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    match parts.get(1).copied().unwrap_or("") {
        "refresh" => {
            ctx.update(build_payload(&ctx).await).await?;
        }
        "cancel" => {
            let id = parts.get(2).copied().unwrap_or("");
            if let Some(mut reminder) = ctx.bot.db.get_reminder(id).await? {
                if reminder.user_id != ctx.user.id {
                    ctx.reply_private(MessagePayload::new().card(error_card(
                        "That reminder isn't yours",
                        "Only the person who set it can cancel it.",
                    )))
                    .await?;
                    return Ok(());
                }
                if reminder.status == "pending" {
                    reminder.status = "cancelled".to_string();
                    ctx.bot.db.update_reminder(&reminder).await?;
                }
            }
            ctx.update(build_payload(&ctx).await).await?;
        }
        _ => {}
    }
    Ok(())
}
