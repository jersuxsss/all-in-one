use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{BRAND, GREEN, MessagePayload, error_card};
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "support",
        about: "Get help, join the support server and open a ticket",
        usage: "/support",
        example: "/support",
        category: Category::Core,
        options: vec![],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let support_url = ctx.bot.support_url().await;
        let github = ctx.bot.config.github_url.clone();
        let in_support = is_support_server(&ctx);
        let card = Card::new("🆘 All In One Support")
            .text(
                "Need help, found a bug or have an idea? Join the support server, open a ticket or browse the source code.",
            )
            .color(BRAND)
            .field("Support server", &support_url)
            .field("GitHub", &github)
            .field(
                "Channels",
                "#support · #bug-reports · #suggestions · #announcements · #faq",
            )
            .footer("All In One · support");
        let mut buttons = vec![
            Button::link("🆘 Support server", &support_url),
            Button::link("⭐ GitHub", &github),
        ];
        if in_support {
            buttons.push(Button::primary("ticket:open", "🎫 Open a ticket"));
        }
        buttons.push(Button::action("help:page:0", "ℹ️ Help"));
        ctx.reply(MessagePayload::new().card(card).buttons(buttons))
            .await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    match ctx.interaction.name.as_str() {
        "ticket:open" => open_ticket(ctx).await,
        "ticket:close" => close_ticket(ctx).await,
        _ => Ok(()),
    }
}

fn is_support_server(ctx: &Ctx) -> bool {
    ctx.interaction
        .server_id
        .as_deref()
        .map(|id| id == ctx.bot.config.support_server_id)
        .unwrap_or(false)
        || ctx
            .server
            .as_ref()
            .map(|s| s.id == ctx.bot.config.support_server_id)
            .unwrap_or(false)
}

async fn open_ticket(ctx: Ctx) -> Result<()> {
    let server_id = ctx
        .interaction
        .server_id
        .clone()
        .or_else(|| ctx.server.as_ref().map(|s| s.id.clone()))
        .unwrap_or_default();
    let channel_id = ctx.channel_id().unwrap_or_default();
    if server_id != ctx.bot.config.support_server_id
        || channel_id != ctx.bot.config.support_channel_id
    {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "Tickets are only available in the support server",
            "Join the All In One Support server and open a ticket from #support.",
        )))
        .await?;
        return Ok(());
    }
    let username = ctx.user.handle();
    let thread_name = format!("ticket-{}", username.to_lowercase());
    let mut existing_thread =
        ctx.bot
            .api
            .list_threads(&channel_id)
            .await
            .ok()
            .and_then(|threads| {
                threads
                    .into_iter()
                    .find(|c| c.name.eq_ignore_ascii_case(&thread_name))
            });
    if existing_thread.is_none() {
        let cached_server = ctx.bot.servers.read().await.get(&server_id).cloned();
        existing_thread = cached_server.and_then(|server| {
            server.channels.into_iter().find(|c| {
                c.kind == "thread"
                    && c.parent_id.as_deref() == Some(channel_id.as_str())
                    && c.name.eq_ignore_ascii_case(&thread_name)
            })
        });
    }
    if let Some(existing) = existing_thread {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "You already have an open ticket",
            format!(
                "Your ticket `{}` is already open in #support. A member of Support Team will help you there.",
                existing.name
            ),
        )))
        .await?;
        return Ok(());
    }
    let starter_card = Card::new("🎫 Ticket opened")
        .text(format!(
            "@{username} opened a support ticket. A member of Support Team will help you in the thread attached to this message."
        ))
        .color(BRAND)
        .field("Opened by", format!("@{username}"))
        .field("Status", "🟢 Open")
        .footer("All In One · Support ticket");
    let starter = match ctx
        .bot
        .api
        .send_message(&channel_id, &MessagePayload::new().card(starter_card))
        .await
    {
        Ok(message) => message,
        Err(err) => {
            tracing::warn!("could not send ticket starter: {err:#}");
            ctx.reply_private(MessagePayload::new().card(error_card(
                "Could not open the ticket",
                "Please try again in a moment or ask in #support.",
            )))
            .await?;
            return Ok(());
        }
    };
    let thread = match ctx
        .bot
        .api
        .create_thread_from_message(&channel_id, &starter.id, &thread_name)
        .await
    {
        Ok(thread) => thread,
        Err(err) => {
            tracing::warn!("could not create ticket thread: {err:#}");
            let _ = ctx.bot.api.delete_message(&channel_id, &starter.id).await;
            ctx.reply_private(MessagePayload::new().card(error_card(
                "Could not open the ticket",
                "Please try again in a moment or ask in #support.",
            )))
            .await?;
            return Ok(());
        }
    };
    let _ = ctx
        .bot
        .api
        .set_channel_overwrite(&thread.id, &server_id, false, "0", "1024")
        .await;
    let _ = ctx
        .bot
        .api
        .set_channel_overwrite(&thread.id, &ctx.user.id, true, "117824", "0")
        .await;
    if !ctx.bot.config.support_role_id.is_empty() {
        let _ = ctx
            .bot
            .api
            .set_channel_overwrite(
                &thread.id,
                &ctx.bot.config.support_role_id,
                false,
                "117824",
                "0",
            )
            .await;
    }
    let ticket_card = Card::new("🎫 Support ticket")
        .text(format!(
            "Hi @{username}, thanks for reaching out! Describe your issue with as much detail as you can — the command you used, what you expected and what happened. A member of Support Team will be with you soon."
        ))
        .color(BRAND)
        .field("Opened by", format!("@{username}"))
        .field("Status", "🟢 Open")
        .field("Tip", "You can close this ticket with the button below.")
        .footer("All In One · Support ticket");
    let ticket_payload = MessagePayload::new()
        .card(ticket_card)
        .buttons(vec![Button::primary("ticket:close", "🔒 Close ticket")]);
    if let Err(err) = ctx.bot.api.send_message(&thread.id, &ticket_payload).await {
        tracing::warn!("could not send ticket card: {err:#}");
    }
    ctx.reply_private(MessagePayload::new().card(
        Card::new("🎫 Ticket opened")
            .text(format!(
                "Your ticket `{}` is ready in #support. A member of Support Team will help you there.",
                thread_name
            ))
            .color(GREEN)
            .field("Thread", thread_name)
            .footer("All In One · Support"),
    ))
    .await?;
    Ok(())
}

async fn close_ticket(ctx: Ctx) -> Result<()> {
    let channel_id = ctx.channel_id().unwrap_or_default();
    let is_support = ctx
        .server
        .as_ref()
        .map(|s| {
            s.owner_id == ctx.user.id
                || s.member(&ctx.user.id)
                    .map(|m| m.roles.contains(&ctx.bot.config.support_role_id))
                    .unwrap_or(false)
        })
        .unwrap_or(false);
    let mut thread_name = ctx
        .channel
        .as_ref()
        .map(|c| c.name.clone())
        .or_else(|| {
            ctx.server
                .as_ref()
                .and_then(|s| s.channel(&channel_id).map(|c| c.name.clone()))
        })
        .unwrap_or_default();
    if thread_name.is_empty() {
        thread_name = ctx
            .bot
            .api
            .list_threads(&ctx.bot.config.support_channel_id)
            .await
            .ok()
            .and_then(|threads| {
                threads
                    .into_iter()
                    .find(|c| c.id == channel_id)
                    .map(|c| c.name)
            })
            .unwrap_or_default();
    }
    let is_creator = !thread_name.is_empty()
        && thread_name.eq_ignore_ascii_case(&format!("ticket-{}", ctx.user.handle()));
    if !is_support && !is_creator {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "Only the ticket creator or Support Team can close this ticket",
            "Ask a member of Support Team to close it for you.",
        )))
        .await?;
        return Ok(());
    }
    ctx.reply(MessagePayload::new().card(
        Card::new("🔒 Ticket closed")
            .text("This ticket has been closed. If you need more help, open a new ticket in #support.")
            .color(GREEN)
            .footer("All In One · Support"),
    ))
    .await?;
    if let Err(err) = ctx.bot.api.delete_thread(&channel_id).await {
        tracing::warn!("could not delete ticket thread {channel_id}: {err:#}");
    }
    Ok(())
}
