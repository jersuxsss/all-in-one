use crate::commands::{Category, CommandSpec, all};
use crate::ctx::Ctx;
use crate::model::{Button, Card, Form, FormField, Menu};
use crate::siteconfig::{ServerConfig, SiteConfig};
use crate::ui::{BRAND, GREEN, MessagePayload, PURPLE, error_card};
use crate::util::format_duration;
use anyhow::Result;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "help",
        about: "Interactive help center for All In One",
        usage: "/help",
        example: "/help",
        category: Category::Core,
        options: vec![],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let payload = help_page(0, &ctx).await;
        ctx.reply(payload).await?;
        Ok(())
    })
}

fn invite_button(ctx: &Ctx) -> Button {
    Button::link("➕ Invite All In One", ctx.bot.invite_url())
}

fn enabled_specs(site: &SiteConfig, server_config: &ServerConfig) -> Vec<CommandSpec> {
    all()
        .into_iter()
        .filter(|spec| !server_config.merged_disabled(site, spec.name))
        .collect()
}

fn spec_about(site: &SiteConfig, server_config: &ServerConfig, spec: &CommandSpec) -> String {
    server_config.merged_about(site, spec.name, spec.about)
}

async fn server_config_for(ctx: &Ctx) -> ServerConfig {
    match ctx.server.as_ref() {
        Some(server) => ctx.bot.server_config(&server.id).await,
        None => ServerConfig::default(),
    }
}

async fn help_page(page: usize, ctx: &Ctx) -> MessagePayload {
    let categories = Category::all();
    let page = page % categories.len();
    let category = categories[page];
    let site = ctx.bot.site_config().await;
    let server_config = server_config_for(ctx).await;
    let specs = enabled_specs(&site, &server_config);
    let server_count = ctx.bot.servers.read().await.len();

    let mut intro = Card::new(format!("✨ {}", site.site.site_name))
        .text("Everything you need in one bot — server insights, tools, games, live polls, reminders, notes, images and more.")
        .color(BRAND)
        .field("Commands", format!("{} ready to use", specs.len()))
        .field("Servers", server_count.to_string())
        .field("Version", env!("CARGO_PKG_VERSION"))
        .field("Prefix", "/")
        .footer("All In One · your all-in-one companion");
    let public_url = site.bot.public_url.trim().to_string();
    if !public_url.is_empty() {
        intro = intro.field("Web", &public_url);
    }

    let mut directory = Card::new(format!(
        "📚 {} · Page {}/{}",
        category.title(),
        page + 1,
        categories.len()
    ))
    .color(category.color());
    let page_specs: Vec<&CommandSpec> = specs
        .iter()
        .filter(|spec| spec.category == category)
        .collect();
    if page_specs.is_empty() {
        directory = directory.text(format!(
            "{} No commands in this category are available right now.",
            category.description()
        ));
    } else {
        directory = directory.text(category.description());
        for spec in &page_specs {
            directory = directory.field(
                format!("/{}", spec.name),
                spec_about(&site, &server_config, spec),
            );
        }
    }
    directory = directory.footer("Pick a command in the menu for details");

    let prev = (page + categories.len() - 1) % categories.len();
    let next = (page + 1) % categories.len();
    let mut buttons = vec![
        Button::action(format!("help:page:{prev}"), "◀ Prev"),
        Button::action(format!("help:page:{next}"), "Next ▶"),
        Button::action("help:random", "🎲 Surprise me"),
        Button::action("help:about", "ℹ️ About"),
    ];
    if site.bot.feedback_enabled {
        buttons.push(Button::action("help:feedback", "💬 Feedback"));
    }
    buttons.push(invite_button(ctx));

    let mut menu = Menu::new("help:jump", "Jump to a command on this page");
    for spec in &page_specs {
        menu = menu.choice(
            spec.name,
            format!(
                "/{} — {}",
                spec.name,
                spec_about(&site, &server_config, spec)
            ),
        );
    }

    MessagePayload::new()
        .cards(vec![intro, directory])
        .buttons(buttons)
        .menu(menu)
}

async fn detail_payload(spec: &CommandSpec, ctx: &Ctx) -> MessagePayload {
    let site = ctx.bot.site_config().await;
    let server_config = server_config_for(ctx).await;
    let about = spec_about(&site, &server_config, spec);
    let mut card = Card::new(format!("🔎 /{}", spec.name))
        .text(about)
        .color(PURPLE)
        .field("Usage", spec.usage)
        .field("Example", spec.example)
        .field("Category", spec.category.title());
    for option in &spec.options {
        let kind = option.kind.clone().unwrap_or_else(|| "text".to_string());
        let required = if option.required.unwrap_or(false) {
            "required"
        } else {
            "optional"
        };
        let mut value = format!("{} · {} · {}", option.about, kind, required);
        if let Some(choices) = &option.choices {
            value.push_str(&format!(" · choices: {}", choices.join(", ")));
        }
        card = card.field(format!("Option · {}", option.name), value);
    }
    card = card.footer("All In One · command reference");

    let buttons = vec![
        Button::action(
            format!("help:page:{}", spec.category.page()),
            "◀ Back to help",
        ),
        Button::action("help:random", "🎲 Another command"),
        invite_button(ctx),
    ];
    MessagePayload::new().card(card).buttons(buttons)
}

async fn about_payload(ctx: &Ctx) -> MessagePayload {
    let uptime = ctx.bot.started_at.elapsed().as_secs() as i64;
    let server_count = ctx.bot.servers.read().await.len();
    let site = ctx.bot.site_config().await;
    let server_config = server_config_for(ctx).await;
    let enabled = enabled_specs(&site, &server_config).len();
    let mut card = Card::new("ℹ️ About All In One")
        .text("All In One is your all-in-one companion for Matador: server insights, profiles, calculators, converters, games, live polls, reminders, notes, images and live lookups — everything you need in one polished bot.")
        .color(BRAND)
        .field("Version", env!("CARGO_PKG_VERSION"))
        .field("Commands", enabled.to_string())
        .field("Uptime", format_duration(uptime))
        .field("Servers", server_count.to_string())
        .field("Invite", ctx.bot.invite_url());
    let public_url = site.bot.public_url.clone();
    if !public_url.is_empty() {
        card = card.field("Web", &public_url);
    }
    card = card.footer("All In One · made for Matador");
    let mut buttons = vec![
        Button::action("help:page:0", "◀ Back to help"),
        invite_button(ctx),
    ];
    if !public_url.is_empty() {
        buttons.push(Button::link("🌐 Web", &public_url));
    }
    MessagePayload::new().card(card).buttons(buttons)
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let name = ctx.interaction.name.clone();
    let parts: Vec<&str> = name.split(':').collect();
    let site = ctx.bot.site_config().await;
    let server_config = server_config_for(&ctx).await;
    match parts.get(1).copied().unwrap_or("") {
        "page" => {
            let page = parts
                .get(2)
                .and_then(|p| p.parse::<usize>().ok())
                .unwrap_or(0);
            ctx.update(help_page(page, &ctx).await).await?;
        }
        "about" => {
            ctx.update(about_payload(&ctx).await).await?;
        }
        "random" => {
            let specs = enabled_specs(&site, &server_config);
            let picked = if specs.is_empty() {
                None
            } else {
                Some(rand::rng().random_range(0..specs.len()))
            };
            if let Some(idx) = picked {
                ctx.update(detail_payload(&specs[idx], &ctx).await).await?;
            } else {
                ctx.update(help_page(0, &ctx).await).await?;
            }
        }
        "jump" => {
            let target = ctx.values.first().cloned().unwrap_or_default();
            if let Some(spec) = crate::commands::find(&target)
                && !server_config.merged_disabled(&site, spec.name)
            {
                ctx.update(detail_payload(&spec, &ctx).await).await?;
            } else {
                ctx.update(help_page(0, &ctx).await).await?;
            }
        }
        "cmd" => {
            let target = parts.get(2).copied().unwrap_or("");
            if let Some(spec) = crate::commands::find(target)
                && !server_config.merged_disabled(&site, spec.name)
            {
                ctx.update(detail_payload(&spec, &ctx).await).await?;
            } else {
                ctx.update(help_page(0, &ctx).await).await?;
            }
        }
        "feedback" => {
            if !site.bot.feedback_enabled {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "Feedback unavailable",
                    "Feedback is temporarily disabled. You can still reach us through the support server.",
                )))
                .await?;
                return Ok(());
            }
            let form = Form {
                id: "feedback".to_string(),
                title: "Share feedback about All In One".to_string(),
                fields: vec![FormField {
                    id: "message".to_string(),
                    label: "What should we improve or add?".to_string(),
                    long: true,
                }],
            };
            ctx.reply(MessagePayload::new().form(form)).await?;
        }
        _ => {
            ctx.update(help_page(0, &ctx).await).await?;
        }
    }
    Ok(())
}

pub async fn on_feedback(ctx: Ctx) -> Result<()> {
    let site = ctx.bot.site_config().await;
    if !site.bot.feedback_enabled {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "Feedback unavailable",
            "Feedback is temporarily disabled. You can still reach us through the support server.",
        )))
        .await?;
        return Ok(());
    }
    let message = ctx
        .arg_str("message")
        .or_else(|| ctx.arg_str("text"))
        .or_else(|| ctx.arg_str("feedback"))
        .unwrap_or_default();
    if !message.is_empty() {
        ctx.bot.log_feedback(&ctx.user.id, &message).await;
    }
    let card = Card::new("💌 Thanks for your feedback!")
        .text(if message.is_empty() {
            "Your feedback was received. Every note helps make All In One better.".to_string()
        } else {
            format!(
                "Your note was received: \"{}\"",
                crate::util::truncate(&message, 200)
            )
        })
        .color(GREEN)
        .footer("All In One · feedback");
    ctx.reply_private(MessagePayload::new().card(card)).await?;
    Ok(())
}
