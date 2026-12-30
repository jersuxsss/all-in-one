use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, Server};
use crate::siteconfig::SiteConfig;
use crate::ui::{BRAND, GREEN, MessagePayload, error_card};
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

struct TicketScope {
    prefix: String,
    welcome: String,
    staff_role_id: String,
    global: bool,
}

fn has_admin_permissions(permissions: &str) -> bool {
    let trimmed = permissions.trim();
    if trimmed.eq_ignore_ascii_case("all") {
        return true;
    }
    trimmed
        .parse::<u64>()
        .map(|bits| bits & 0x8 != 0)
        .unwrap_or(false)
}

fn member_has_admin_role(server: &Server, user_id: &str) -> bool {
    if server.owner_id == user_id {
        return true;
    }
    let Some(member) = server.member(user_id) else {
        return false;
    };
    server.roles.iter().any(|role| {
        member.roles.iter().any(|id| id == &role.id) && has_admin_permissions(&role.permissions)
    })
}

pub fn panel_spec() -> CommandSpec {
    CommandSpec {
        name: "ticketpanel",
        about: "Post a ticket panel in this server",
        usage: "/ticketpanel",
        example: "/ticketpanel",
        category: Category::Core,
        options: vec![],
        handler: panel_handler,
    }
}

pub fn panel_handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let Some(server) = ctx.server.clone() else {
            ctx.reply_private(MessagePayload::new().card(error_card(
                "Use this in a server",
                "Run /ticketpanel in the server where you want the ticket panel.",
            )))
            .await?;
            return Ok(());
        };
        if !member_has_admin_role(&server, &ctx.user.id) {
            ctx.reply_private(MessagePayload::new().card(error_card(
                "Admin permissions required",
                "Only the server owner or an admin can post the ticket panel.",
            )))
            .await?;
            return Ok(());
        }
        let config = ctx.bot.server_config(&server.id).await;
        if !config.tickets.enabled {
            ctx.reply_private(MessagePayload::new().card(error_card(
                "Tickets are disabled",
                "Enable tickets for this server first in the dashboard → Configure → Tickets.",
            )))
            .await?;
            return Ok(());
        }
        let card = Card::new("🎫 Support tickets")
            .text("Need help? Click the button below to open a private ticket with the staff team.")
            .color(BRAND)
            .field("Server", &server.name)
            .footer("All In One · Tickets");
        let payload = MessagePayload::new()
            .card(card)
            .buttons(vec![Button::primary("ticket:open", "🎫 Open a ticket")]);
        ctx.reply(payload).await?;
        Ok(())
    })
}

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
        let site = ctx.bot.site_config().await;
        let support_url = ctx.bot.support_url().await;
        let github = ctx.bot.github_url().await;
        let public_url = site.bot.public_url.clone();
        let in_support = is_support_server(&ctx, &site);
        let mut card = Card::new(format!("🆘 {}", site.content.support_card_title))
            .text(&site.bot.support_card_text)
            .color(BRAND)
            .field("Support server", &support_url)
            .field("GitHub", &github);
        if !site.bot.support_channels_text.is_empty() {
            card = card.field("Channels", &site.bot.support_channels_text);
        }
        if !public_url.is_empty() {
            card = card.field("Web", &public_url);
        }
        card = card.footer("All In One · support");
        let mut buttons = vec![
            Button::link("🆘 Support server", &support_url),
            Button::link("⭐ GitHub", &github),
        ];
        if !public_url.is_empty() {
            buttons.push(Button::link("🌐 Web", &public_url));
        }
        if in_support && site.bot.tickets_enabled {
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

fn is_support_server(ctx: &Ctx, site: &SiteConfig) -> bool {
    let support_server = &site.bot.support_server_id;
    ctx.interaction
        .server_id
        .as_deref()
        .map(|id| id == support_server)
        .unwrap_or(false)
        || ctx
            .server
            .as_ref()
            .map(|s| &s.id == support_server)
            .unwrap_or(false)
}

fn apply_vars(template: &str, username: &str, thread_name: &str, prefix: &str) -> String {
    template
        .replace("{username}", username)
        .replace("{thread}", thread_name)
        .replace("{prefix}", prefix)
}

async fn open_ticket(ctx: Ctx) -> Result<()> {
    let site = ctx.bot.site_config().await;
    let server_id = ctx
        .interaction
        .server_id
        .clone()
        .or_else(|| ctx.server.as_ref().map(|s| s.id.clone()))
        .unwrap_or_default();
    let channel_id = ctx.channel_id().unwrap_or_default();
    let server_config = ctx.bot.server_config(&server_id).await;
    let is_global_support =
        server_id == site.bot.support_server_id && channel_id == site.bot.support_channel_id;
    let scope = if is_global_support && site.bot.tickets_enabled {
        TicketScope {
            prefix: site.bot.ticket_prefix.clone(),
            welcome: site.bot.ticket_welcome.clone(),
            staff_role_id: site.bot.support_role_id.clone(),
            global: true,
        }
    } else if server_config.tickets.enabled {
        TicketScope {
            prefix: server_config.tickets.prefix.clone(),
            welcome: server_config.tickets.welcome.clone(),
            staff_role_id: server_config.tickets.staff_role_id.clone(),
            global: false,
        }
    } else if is_global_support {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "Tickets are disabled",
            "Support tickets are temporarily disabled. Join the support server or use /support for help.",
        )))
        .await?;
        return Ok(());
    } else {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "Tickets are not enabled here",
            "This server has not enabled tickets yet. Ask a server admin to configure them in the dashboard → Configure → Tickets.",
        )))
        .await?;
        return Ok(());
    };
    let username = ctx.user.handle();
    let prefix = scope.prefix.clone();
    let thread_name = format!("{prefix}{}", username.to_lowercase());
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
                "Your ticket `{}` is already open. A member of the team will help you there.",
                existing.name
            ),
        )))
        .await?;
        return Ok(());
    }
    let starter_template = if scope.global {
        site.bot.ticket_starter_text.clone()
    } else {
        "**@{username}** opened a ticket. A member of the staff team will help here.".to_string()
    };
    let starter_text = apply_vars(&starter_template, &username, &thread_name, &prefix);
    let starter_card = Card::new("🎫 Ticket opened")
        .text(starter_text)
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
                if scope.global {
                    "Please try again in a moment or ask in #support."
                } else {
                    "Please try again in a moment or ask a server admin for help."
                },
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
                if scope.global {
                    "Please try again in a moment or ask in #support."
                } else {
                    "Please try again in a moment or ask a server admin for help."
                },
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
    if !scope.staff_role_id.is_empty() {
        let _ = ctx
            .bot
            .api
            .set_channel_overwrite(&thread.id, &scope.staff_role_id, false, "117824", "0")
            .await;
    }
    let welcome_text = apply_vars(&scope.welcome, &username, &thread_name, &prefix);
    let ticket_card = Card::new("🎫 Support ticket")
        .text(welcome_text)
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
    let destination = if scope.global {
        "in #support"
    } else {
        "in this channel"
    };
    ctx.reply_private(MessagePayload::new().card(
        Card::new("🎫 Ticket opened")
            .text(format!(
                "Your ticket `{}` is ready {destination}. A member of the team will help you there.",
                thread_name
            ))
            .color(GREEN)
            .field("Thread", thread_name)
            .footer("All In One · Tickets"),
    ))
    .await?;
    Ok(())
}

async fn close_ticket(ctx: Ctx) -> Result<()> {
    let site = ctx.bot.site_config().await;
    let channel_id = ctx.channel_id().unwrap_or_default();
    let server_id = ctx
        .interaction
        .server_id
        .clone()
        .or_else(|| ctx.server.as_ref().map(|s| s.id.clone()))
        .unwrap_or_default();
    let server_config = ctx.bot.server_config(&server_id).await;
    let is_global_server = server_id == site.bot.support_server_id;
    let staff_role = if is_global_server && !site.bot.support_role_id.is_empty() {
        site.bot.support_role_id.clone()
    } else {
        server_config.tickets.staff_role_id.clone()
    };
    let is_support = ctx
        .server
        .as_ref()
        .map(|server| {
            member_has_admin_role(server, &ctx.user.id)
                || (!staff_role.is_empty()
                    && server
                        .member(&ctx.user.id)
                        .map(|member| member.roles.contains(&staff_role))
                        .unwrap_or(false))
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
    if thread_name.is_empty() && is_global_server {
        thread_name = ctx
            .bot
            .api
            .list_threads(&site.bot.support_channel_id)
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
    let username = ctx.user.handle();
    let prefixes = [
        site.bot.ticket_prefix.as_str(),
        server_config.tickets.prefix.as_str(),
    ];
    let is_creator = !thread_name.is_empty()
        && prefixes.iter().any(|prefix| {
            thread_name.eq_ignore_ascii_case(&format!("{prefix}{}", username.to_lowercase()))
        });
    if !is_support && !is_creator {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "Only the ticket creator or staff can close this ticket",
            "Ask a member of the staff team to close it for you.",
        )))
        .await?;
        return Ok(());
    }
    let template = if is_global_server || server_config.tickets.closed_message.trim().is_empty() {
        site.bot.ticket_closed_message.clone()
    } else {
        server_config.tickets.closed_message.clone()
    };
    let closed_text = apply_vars(
        &template,
        &username,
        &thread_name,
        &server_config.tickets.prefix,
    );
    ctx.reply(
        MessagePayload::new().card(
            Card::new("🔒 Ticket closed")
                .text(closed_text)
                .color(GREEN)
                .footer("All In One · Tickets"),
        ),
    )
    .await?;
    if let Err(err) = ctx.bot.api.delete_thread(&channel_id).await {
        tracing::warn!("could not delete ticket thread {channel_id}: {err:#}");
    }
    Ok(())
}
