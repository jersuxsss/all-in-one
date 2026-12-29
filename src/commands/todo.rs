use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef, Form, FormField, User};
use crate::store::TodoItem;
use crate::ui::{MessagePayload, TEAL, error_card};
use crate::util::{short_id, truncate};
use anyhow::Result;
use chrono::Utc;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "todo",
        about: "Keep a personal to-do list with one-click updates",
        usage: "/todo action:<add|list|done|remove|clear> [text:<text>]",
        example: "/todo action:add text:Buy milk",
        category: Category::Productivity,
        options: vec![
            CommandOptionDef::text(
                "action",
                "What to do: add, list, done, remove or clear",
                true,
            )
            .with_choices(&["add", "list", "done", "remove", "clear"]),
            CommandOptionDef::text(
                "text",
                "Item text (for add) or item ID / words to match",
                false,
            ),
        ],
        handler,
    }
}

fn list_payload(items: &[TodoItem], _user: &User) -> MessagePayload {
    if items.is_empty() {
        let card = Card::new("📝 Your to-do list")
            .text("Nothing here yet. Add something with /todo action:add text:Buy milk")
            .color(TEAL)
            .field("Open", "0")
            .field("Done", "0")
            .field("Total", "0")
            .footer("All In One · todos");
        return MessagePayload::new().card(card).buttons(vec![
            Button::primary("todo:addform", "➕ Add item"),
            Button::action("todo:refresh", "🔄 Refresh"),
            Button::action("help:page:4", "ℹ️ Help"),
        ]);
    }
    let open = items.iter().filter(|i| !i.done).count();
    let done = items.len() - open;
    let completion = (done * 100) / items.len();
    let mut card = Card::new("📝 Your to-do list")
        .text(format!(
            "{} open · {} done — tap a button to update.",
            open, done
        ))
        .color(TEAL)
        .field("Open", open.to_string())
        .field("Done", done.to_string())
        .field("Total", items.len().to_string())
        .field("Completion", format!("{completion}%"));
    for item in items.iter().take(15) {
        let name = if item.done {
            format!("✅ #{}", item.id)
        } else {
            format!("☐ #{}", item.id)
        };
        card = card.field(name, truncate(&item.text, 80));
    }
    let mut footer = "All In One · todos".to_string();
    if items.len() > 15 {
        footer = format!("Showing 15 of {} items · All In One", items.len());
    }
    card = card.footer(footer);

    let mut buttons: Vec<Button> = Vec::new();
    for item in items.iter().filter(|i| !i.done).take(4) {
        buttons.push(Button::action(
            format!("todo:done:{}", item.id),
            format!("✅ #{}", item.id),
        ));
    }
    for item in items.iter().filter(|i| i.done).take(2) {
        buttons.push(Button::action(
            format!("todo:remove:{}", item.id),
            format!("🗑️ #{}", item.id),
        ));
    }
    if done > 0 {
        buttons.push(Button::action("todo:clear", "🧹 Clear done"));
    }
    buttons.push(Button::action("todo:addform", "➕ Add item"));
    buttons.push(Button::action("help:page:4", "ℹ️ Help"));
    MessagePayload::new().card(card).buttons(buttons)
}

fn find_index(items: &[TodoItem], needle: &str) -> Option<usize> {
    let needle = needle.trim();
    if needle.is_empty() {
        return None;
    }
    let lower = needle.to_lowercase();
    items
        .iter()
        .position(|i| i.id.eq_ignore_ascii_case(needle))
        .or_else(|| {
            items
                .iter()
                .position(|i| i.text.to_lowercase().contains(&lower))
        })
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        if ctx.user.id.is_empty() {
            ctx.reply_private(MessagePayload::new().card(error_card(
                "I couldn't identify your account",
                "Please try the command again.",
            )))
            .await?;
            return Ok(());
        }
        let action = ctx
            .arg_str("action")
            .unwrap_or_else(|| "list".to_string())
            .to_lowercase();
        let text = ctx.arg_str("text").unwrap_or_default();
        let user_id = ctx.user.id.clone();
        let items = ctx.bot.db.list_todos(&user_id).await?;
        match action.as_str() {
            "add" => {
                if text.is_empty() {
                    ctx.reply_private(MessagePayload::new().card(error_card(
                        "Nothing to add",
                        "Try /todo action:add text:Buy milk",
                    )))
                    .await?;
                    return Ok(());
                }
                let mut id = short_id();
                while items.iter().any(|i| i.id == id) {
                    id = short_id();
                }
                let item = TodoItem {
                    id,
                    text: truncate(&text, 200),
                    done: false,
                    created_at: Utc::now().timestamp(),
                };
                ctx.bot.db.add_todo(&user_id, &item).await?;
            }
            "list" => {}
            "done" | "complete" => {
                let Some(idx) = find_index(&items, &text) else {
                    ctx.reply_private(MessagePayload::new().card(error_card(
                        "Item not found",
                        "Use /todo action:list to see your items and their IDs.",
                    )))
                    .await?;
                    return Ok(());
                };
                ctx.bot
                    .db
                    .set_todo_done(&user_id, &items[idx].id, true)
                    .await?;
            }
            "remove" | "delete" => {
                let Some(idx) = find_index(&items, &text) else {
                    ctx.reply_private(MessagePayload::new().card(error_card(
                        "Item not found",
                        "Use /todo action:list to see your items and their IDs.",
                    )))
                    .await?;
                    return Ok(());
                };
                ctx.bot.db.remove_todo(&user_id, &items[idx].id).await?;
            }
            "clear" => {
                ctx.bot
                    .db
                    .clear_todos(&user_id, text.eq_ignore_ascii_case("all"))
                    .await?;
            }
            _ => {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "Unknown action",
                    "Use add, list, done, remove or clear. Example: /todo action:add text:Buy milk",
                )))
                .await?;
                return Ok(());
            }
        }
        let items = ctx.bot.db.list_todos(&user_id).await?;
        ctx.reply_private(list_payload(&items, &ctx.user)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    if ctx.user.id.is_empty() {
        return Ok(());
    }
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    let action = parts.get(1).copied().unwrap_or("");
    let id = parts.get(2).copied().unwrap_or("");
    let user_id = ctx.user.id.clone();
    match action {
        "done" => {
            ctx.bot.db.set_todo_done(&user_id, id, true).await?;
        }
        "remove" => {
            ctx.bot.db.remove_todo(&user_id, id).await?;
        }
        "clear" => {
            ctx.bot.db.clear_todos(&user_id, false).await?;
        }
        "refresh" => {}
        "addform" => {
            let form = Form {
                id: "todo_add".to_string(),
                title: "Add a to-do item".to_string(),
                fields: vec![FormField {
                    id: "text".to_string(),
                    label: "What do you need to do?".to_string(),
                    long: false,
                }],
            };
            ctx.reply(MessagePayload::new().form(form)).await?;
            return Ok(());
        }
        _ => {}
    }
    let items = ctx.bot.db.list_todos(&user_id).await?;
    ctx.update(list_payload(&items, &ctx.user)).await?;
    Ok(())
}

pub async fn on_form(ctx: Ctx) -> Result<()> {
    if ctx.user.id.is_empty() {
        return Ok(());
    }
    let text = ctx
        .arg_str("text")
        .or_else(|| ctx.arg_str("item"))
        .unwrap_or_default();
    if text.is_empty() {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "Nothing to add",
            "Try /todo action:add text:Buy milk",
        )))
        .await?;
        return Ok(());
    }
    let user_id = ctx.user.id.clone();
    let items = ctx.bot.db.list_todos(&user_id).await?;
    let mut id = short_id();
    while items.iter().any(|i| i.id == id) {
        id = short_id();
    }
    let item = TodoItem {
        id,
        text: truncate(&text, 200),
        done: false,
        created_at: Utc::now().timestamp(),
    };
    ctx.bot.db.add_todo(&user_id, &item).await?;
    let items = ctx.bot.db.list_todos(&user_id).await?;
    ctx.reply_private(list_payload(&items, &ctx.user)).await?;
    Ok(())
}
