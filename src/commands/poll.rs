use crate::bot::Bot;
use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef, Menu};
use crate::store::Poll;
use crate::ui::{BRAND, GREEN, MessagePayload, error_card};
use crate::util::{plural, short_id, truncate};
use anyhow::Result;
use chrono::Utc;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "poll",
        about: "Create a live poll with clickable options",
        usage: "/poll question:<question> [options:<a, b, c>]",
        example: "/poll question:Pizza or sushi? options:Pizza, Sushi",
        category: Category::Interactive,
        options: vec![
            CommandOptionDef::text("question", "What do you want to ask?", true),
            CommandOptionDef::text(
                "options",
                "Choices separated by commas (default: Yes, No)",
                false,
            ),
        ],
        handler,
    }
}

fn parse_options(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in raw.split([',', '|', ';', '\n']) {
        let cleaned = part.trim();
        if cleaned.is_empty() {
            continue;
        }
        if out.iter().any(|o| o.eq_ignore_ascii_case(cleaned)) {
            continue;
        }
        out.push(cleaned.to_string());
        if out.len() >= 10 {
            break;
        }
    }
    out
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let question = match ctx.arg_str("question") {
            Some(q) if q.chars().count() >= 2 => q,
            _ => {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "Poll needs a question",
                    "Try /poll question:What should we build next? options:Bot, Website, API",
                )))
                .await?;
                return Ok(());
            }
        };
        let raw_options = ctx
            .arg_str("options")
            .unwrap_or_else(|| "Yes, No".to_string());
        let options = parse_options(&raw_options);
        if options.len() < 2 {
            ctx.reply_private(MessagePayload::new().card(error_card(
                "Poll needs at least two choices",
                "Separate the choices with commas, for example: options:Yes, No, Maybe",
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
                    "Polls have to be created inside a channel.",
                )))
                .await?;
                return Ok(());
            }
        };
        let mut poll_id = short_id();
        while ctx.bot.db.get_poll(&poll_id).await?.is_some() {
            poll_id = short_id();
        }
        let poll = Poll {
            id: poll_id.clone(),
            channel_id,
            server_id: ctx
                .interaction
                .server_id
                .clone()
                .or_else(|| ctx.server.as_ref().map(|s| s.id.clone())),
            author_id: ctx.user.id.clone(),
            author_name: ctx.user.handle(),
            question,
            options,
            votes: Default::default(),
            voter_names: Default::default(),
            closed: false,
            created_at: Utc::now().timestamp(),
        };
        ctx.bot.db.insert_poll(&poll).await?;
        let _ = ctx.bot.db.bump_stat("polls_created", 1).await;
        let payload = poll_payload(&poll, &ctx.bot).await;
        ctx.reply(payload).await?;
        Ok(())
    })
}

async fn poll_payload(poll: &Poll, bot: &Bot) -> MessagePayload {
    let total = poll.votes.len();
    let mut card = Card::new(format!("📊 {}", truncate(&poll.question, 80)))
        .text(if poll.closed {
            "Final results — this poll has ended."
        } else {
            "Vote below — results update live."
        })
        .color(if poll.closed { GREEN } else { BRAND });
    let mut counts = vec![0usize; poll.options.len()];
    for option_idx in poll.votes.values() {
        if let Some(count) = counts.get_mut(*option_idx) {
            *count += 1;
        }
    }
    let leading = counts
        .iter()
        .enumerate()
        .max_by_key(|(_, count)| **count)
        .filter(|(_, count)| **count > 0)
        .map(|(i, count)| {
            format!(
                "{} · {} {}",
                truncate(&poll.options[i], 50),
                count,
                plural(*count, "vote", "votes")
            )
        });
    if let Some(leading) = &leading {
        card = card.field(if poll.closed { "Winner" } else { "Leading" }, leading);
    }
    for (i, option) in poll.options.iter().enumerate() {
        let count = counts[i];
        let pct = (count * 100).checked_div(total).unwrap_or(0);
        let voters: Vec<String> = poll
            .votes
            .iter()
            .filter(|(_, v)| **v == i)
            .filter_map(|(uid, _)| poll.voter_names.get(uid).cloned())
            .collect();
        let mut value = format!("{} {} · {}%", count, plural(count, "vote", "votes"), pct);
        if !voters.is_empty() {
            value.push_str(&format!(" — {}", voters.join(", ")));
        }
        card = card.field(format!("{}. {}", i + 1, truncate(option, 40)), value);
    }
    card = card
        .field("Total votes", total.to_string())
        .field("Options", poll.options.len().to_string())
        .footer(format!(
            "Poll #{} · {} {} · {}",
            poll.id,
            total,
            plural(total, "vote", "votes"),
            if poll.closed {
                "Closed"
            } else {
                "Click an option to vote"
            }
        ));
    let mut payload = MessagePayload::new().card(card);
    if !poll.closed {
        let mut buttons: Vec<Button> = Vec::new();
        if poll.options.len() <= 6 {
            for (i, option) in poll.options.iter().enumerate() {
                let id = format!("poll:vote:{}:{}", poll.id, i);
                let label = truncate(option, 40);
                if i == 0 {
                    buttons.push(Button::primary(id, label));
                } else {
                    buttons.push(Button::action(id, label));
                }
            }
        } else {
            let mut menu = Menu::new(format!("poll:pick:{}", poll.id), "Choose an option to vote");
            for (i, option) in poll.options.iter().enumerate() {
                menu = menu.choice(i.to_string(), truncate(option, 80));
            }
            payload = payload.menu(menu);
        }
        buttons.push(Button::action(
            format!("poll:end:{}", poll.id),
            "🔒 End poll",
        ));
        buttons.push(Button::action(
            format!("poll:refresh:{}", poll.id),
            "🔄 Refresh",
        ));
        buttons.push(Button::action("help:page:2", "ℹ️ Help"));
        payload = payload.buttons(buttons);
    } else {
        payload = payload.buttons(vec![
            Button::action(format!("poll:refresh:{}", poll.id), "🔄 Refresh"),
            Button::action("help:page:2", "ℹ️ Help"),
        ]);
    }
    let _ = bot;
    payload
}

async fn handle_vote(ctx: &Ctx, poll_id: &str, idx: usize) -> Result<()> {
    let Some(mut poll) = ctx.bot.db.get_poll(poll_id).await? else {
        ctx.reply_private(
            MessagePayload::new().card(error_card("Poll not found", "This poll no longer exists.")),
        )
        .await?;
        return Ok(());
    };
    if poll.closed {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "This poll has ended",
            "Ask the creator to start a new one.",
        )))
        .await?;
        return Ok(());
    }
    if idx >= poll.options.len() {
        return Ok(());
    }
    poll.votes.insert(ctx.user.id.clone(), idx);
    poll.voter_names
        .insert(ctx.user.id.clone(), ctx.user.handle());
    ctx.bot.db.update_poll(&poll).await?;
    let payload = poll_payload(&poll, &ctx.bot).await;
    ctx.update(payload).await?;
    Ok(())
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    let action = parts.get(1).copied().unwrap_or("");
    let poll_id = parts.get(2).copied().unwrap_or("");
    match action {
        "vote" => {
            let idx: usize = match parts.get(3).and_then(|p| p.parse().ok()) {
                Some(idx) => idx,
                None => return Ok(()),
            };
            handle_vote(&ctx, poll_id, idx).await?;
        }
        "pick" => {
            let idx: usize = match ctx.values.first().and_then(|v| v.parse().ok()) {
                Some(idx) => idx,
                None => return Ok(()),
            };
            handle_vote(&ctx, poll_id, idx).await?;
        }
        "end" => {
            let Some(mut poll) = ctx.bot.db.get_poll(poll_id).await? else {
                ctx.reply_private(
                    MessagePayload::new()
                        .card(error_card("Poll not found", "This poll no longer exists.")),
                )
                .await?;
                return Ok(());
            };
            if poll.author_id != ctx.user.id {
                let author = poll.author_name.clone();
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "Only the creator can end this poll",
                    format!("Ask @{author} to close it."),
                )))
                .await?;
                return Ok(());
            }
            poll.closed = true;
            ctx.bot.db.update_poll(&poll).await?;
            let payload = poll_payload(&poll, &ctx.bot).await;
            ctx.update(payload).await?;
        }
        "refresh" => {
            if let Some(poll) = ctx.bot.db.get_poll(poll_id).await? {
                let payload = poll_payload(&poll, &ctx.bot).await;
                ctx.update(payload).await?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse_options;

    #[test]
    fn splits_and_dedupes_options() {
        assert_eq!(parse_options("Yes, No"), vec!["Yes", "No"]);
        assert_eq!(parse_options("a | b ; c"), vec!["a", "b", "c"]);
        assert_eq!(parse_options("Yes, yes, YES, No"), vec!["Yes", "No"]);
        assert_eq!(parse_options(" , , "), Vec::<String>::new());
    }

    #[test]
    fn caps_at_ten_options() {
        let raw = (1..=15)
            .map(|i| format!("Option {i}"))
            .collect::<Vec<_>>()
            .join(", ");
        assert_eq!(parse_options(&raw).len(), 10);
    }
}
