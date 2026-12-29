use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef, Form, FormField};
use crate::store::Note;
use crate::ui::{MessagePayload, TEAL, error_card};
use crate::util::{human_ts, short_id, truncate};
use anyhow::Result;
use chrono::Utc;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "note",
        about: "Save personal notes in SQLite and read them later",
        usage: "/note action:<add|list|view|remove|clear> [title:<title>] [body:<text>]",
        example: "/note action:add title:Deploy checklist body:Run tests, tag, push",
        category: Category::Productivity,
        options: vec![
            CommandOptionDef::text("action", "add, list, view, remove or clear", true)
                .with_choices(&["add", "list", "view", "remove", "clear"]),
            CommandOptionDef::text(
                "title",
                "Note title (for add) or note ID / words to match",
                false,
            ),
            CommandOptionDef::text("body", "Note content (for add)", false),
        ],
        handler,
    }
}

fn list_payload(notes: &[Note]) -> MessagePayload {
    if notes.is_empty() {
        let card = Card::new("🗒️ Your notes")
            .text("No notes yet. Add one with /note action:add title:My note body:Hello!")
            .color(TEAL)
            .field("Notes", "0")
            .footer("All In One · notes");
        return MessagePayload::new().card(card).buttons(vec![
            Button::primary("note:addform", "➕ New note"),
            Button::action("note:refresh", "🔄 Refresh"),
            Button::action("help:page:4", "ℹ️ Help"),
        ]);
    }
    let latest = notes.iter().map(|n| n.updated_at).max().unwrap_or(0);
    let mut card = Card::new("🗒️ Your notes")
        .text(format!(
            "{} note{} saved — tap one to read it.",
            notes.len(),
            if notes.len() == 1 { "" } else { "s" }
        ))
        .color(TEAL)
        .field("Notes", notes.len().to_string())
        .field("Last updated", human_ts(latest));
    for note in notes.iter().take(15) {
        let preview = if note.body.trim().is_empty() {
            "(empty)".to_string()
        } else {
            truncate(&note.body, 80)
        };
        card = card.field(
            format!("📄 {} · #{}", truncate(&note.title, 40), note.id),
            format!("{preview} · updated {}", human_ts(note.updated_at)),
        );
    }
    card = card.footer("All In One · notes");
    let mut buttons: Vec<Button> = notes
        .iter()
        .take(6)
        .map(|note| {
            Button::action(
                format!("note:view:{}", note.id),
                format!("📄 {}", truncate(&note.title, 20)),
            )
        })
        .collect();
    buttons.push(Button::action("note:addform", "➕ New note"));
    buttons.push(Button::action("note:clear", "🧹 Clear all"));
    buttons.push(Button::action("help:page:4", "ℹ️ Help"));
    MessagePayload::new().card(card).buttons(buttons)
}

fn note_payload(note: &Note) -> MessagePayload {
    let words = note.body.split_whitespace().count();
    let card = Card::new(format!("📄 {}", truncate(&note.title, 80)))
        .text(if note.body.trim().is_empty() {
            "(empty note)".to_string()
        } else {
            truncate(&note.body, 900)
        })
        .color(TEAL)
        .field("Title", truncate(&note.title, 80))
        .field("ID", &note.id)
        .field("Words", words.to_string())
        .field("Characters", note.body.chars().count().to_string())
        .field("Created", human_ts(note.created_at))
        .field("Updated", human_ts(note.updated_at))
        .footer("All In One · notes");
    MessagePayload::new().card(card).buttons(vec![
        Button::action(format!("note:remove:{}", note.id), "🗑️ Delete"),
        Button::action("note:list", "📋 Back to list"),
        Button::action("help:page:4", "ℹ️ Help"),
    ])
}

fn find_note<'a>(notes: &'a [Note], needle: &str) -> Option<&'a Note> {
    let needle = needle.trim();
    if needle.is_empty() {
        return None;
    }
    let lower = needle.to_lowercase();
    notes
        .iter()
        .find(|n| n.id.eq_ignore_ascii_case(needle))
        .or_else(|| {
            notes
                .iter()
                .find(|n| n.title.to_lowercase().contains(&lower))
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
        let title = ctx.arg_str("title").unwrap_or_default();
        let body = ctx.arg_str("body").unwrap_or_default();
        let user_id = ctx.user.id.clone();
        match action.as_str() {
            "add" => {
                if title.is_empty() {
                    ctx.reply_private(MessagePayload::new().card(error_card(
                        "A note needs a title",
                        "Try /note action:add title:Deploy checklist body:Run tests, tag, push",
                    )))
                    .await?;
                    return Ok(());
                }
                let notes = ctx.bot.db.list_notes(&user_id).await?;
                let mut id = short_id();
                while notes.iter().any(|n| n.id == id) {
                    id = short_id();
                }
                let now = Utc::now().timestamp();
                let note = Note {
                    id,
                    user_id: user_id.clone(),
                    title: truncate(&title, 100),
                    body: truncate(&body, 4000),
                    created_at: now,
                    updated_at: now,
                };
                ctx.bot.db.add_note(&note).await?;
                let _ = ctx.bot.db.bump_stat("notes_created", 1).await;
                ctx.reply_private(note_payload(&note)).await?;
            }
            "list" => {
                let notes = ctx.bot.db.list_notes(&user_id).await?;
                ctx.reply_private(list_payload(&notes)).await?;
            }
            "view" => {
                let notes = ctx.bot.db.list_notes(&user_id).await?;
                let Some(note) = find_note(&notes, &title) else {
                    ctx.reply_private(MessagePayload::new().card(error_card(
                        "Note not found",
                        "Use /note action:list to see your notes and their IDs.",
                    )))
                    .await?;
                    return Ok(());
                };
                ctx.reply_private(note_payload(note)).await?;
            }
            "remove" | "delete" => {
                let notes = ctx.bot.db.list_notes(&user_id).await?;
                let Some(note) = find_note(&notes, &title) else {
                    ctx.reply_private(MessagePayload::new().card(error_card(
                        "Note not found",
                        "Use /note action:list to see your notes and their IDs.",
                    )))
                    .await?;
                    return Ok(());
                };
                ctx.bot.db.remove_note(&user_id, &note.id).await?;
                let notes = ctx.bot.db.list_notes(&user_id).await?;
                ctx.reply_private(list_payload(&notes)).await?;
            }
            "clear" => {
                let removed = ctx.bot.db.clear_notes(&user_id).await?;
                let card = Card::new("🧹 Notes cleared")
                    .text(format!(
                        "Removed {} note{} from your collection.",
                        removed,
                        if removed == 1 { "" } else { "s" }
                    ))
                    .color(TEAL)
                    .field("Removed", removed.to_string())
                    .field("Remaining", "0")
                    .footer("All In One · notes");
                ctx.reply_private(MessagePayload::new().card(card).buttons(vec![
                    Button::action("note:list", "📋 View notes"),
                    Button::action("help:page:4", "ℹ️ Help"),
                ]))
                .await?;
            }
            _ => {
                ctx.reply_private(
                    MessagePayload::new().card(error_card(
                        "Unknown action",
                        "Use add, list, view, remove or clear. Example: /note action:add title:My note body:Hello!",
                    )),
                )
                .await?;
            }
        }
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
        "view" => {
            if let Some(note) = ctx.bot.db.get_note(&user_id, id).await? {
                ctx.update(note_payload(&note)).await?;
            } else {
                let notes = ctx.bot.db.list_notes(&user_id).await?;
                ctx.update(list_payload(&notes)).await?;
            }
        }
        "remove" => {
            ctx.bot.db.remove_note(&user_id, id).await?;
            let notes = ctx.bot.db.list_notes(&user_id).await?;
            ctx.update(list_payload(&notes)).await?;
        }
        "list" | "refresh" => {
            let notes = ctx.bot.db.list_notes(&user_id).await?;
            ctx.update(list_payload(&notes)).await?;
        }
        "clear" => {
            ctx.bot.db.clear_notes(&user_id).await?;
            let notes = ctx.bot.db.list_notes(&user_id).await?;
            ctx.update(list_payload(&notes)).await?;
        }
        "addform" => {
            let form = Form {
                id: "note_add".to_string(),
                title: "New note".to_string(),
                fields: vec![
                    FormField {
                        id: "title".to_string(),
                        label: "Note title".to_string(),
                        long: false,
                    },
                    FormField {
                        id: "body".to_string(),
                        label: "Note content".to_string(),
                        long: true,
                    },
                ],
            };
            ctx.reply(MessagePayload::new().form(form)).await?;
        }
        _ => {}
    }
    Ok(())
}

pub async fn on_form(ctx: Ctx) -> Result<()> {
    if ctx.user.id.is_empty() {
        return Ok(());
    }
    let title = ctx.arg_str("title").unwrap_or_default();
    let body = ctx.arg_str("body").unwrap_or_default();
    if title.is_empty() {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "A note needs a title",
            "Try /note action:add title:Deploy checklist body:Run tests, tag, push",
        )))
        .await?;
        return Ok(());
    }
    let user_id = ctx.user.id.clone();
    let notes = ctx.bot.db.list_notes(&user_id).await?;
    let mut id = short_id();
    while notes.iter().any(|n| n.id == id) {
        id = short_id();
    }
    let now = Utc::now().timestamp();
    let note = Note {
        id,
        user_id: user_id.clone(),
        title: truncate(&title, 100),
        body: truncate(&body, 4000),
        created_at: now,
        updated_at: now,
    };
    ctx.bot.db.add_note(&note).await?;
    let _ = ctx.bot.db.bump_stat("notes_created", 1).await;
    ctx.reply_private(note_payload(&note)).await?;
    Ok(())
}
