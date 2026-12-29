use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{BLUE, MessagePayload, error_card};
use crate::util::truncate;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "roles",
        about: "List this server's roles with positions, colors and member counts",
        usage: "/roles [sort:<position|name|members>]",
        example: "/roles sort:members",
        category: Category::Core,
        options: vec![
            CommandOptionDef::text("sort", "Sort by: position, name or members", false)
                .with_choices(&["position", "name", "members"]),
        ],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let sort = ctx
            .arg_str("sort")
            .unwrap_or_else(|| "position".to_string())
            .to_lowercase();
        let payload = build_payload(&ctx, &sort);
        ctx.reply(payload).await?;
        Ok(())
    })
}

fn build_payload(ctx: &Ctx, sort: &str) -> MessagePayload {
    let Some(server) = ctx.server.clone() else {
        return MessagePayload::new().card(error_card(
            "This only works in a server",
            "Run /roles inside a server channel.",
        ));
    };
    let sort = match sort {
        "name" | "members" => sort,
        _ => "position",
    };
    let member_count = |role_id: &str| {
        server
            .members
            .iter()
            .filter(|m| m.roles.iter().any(|id| id == role_id))
            .count()
    };
    let mut roles: Vec<_> = server
        .roles
        .iter()
        .filter(|r| !r.name.eq_ignore_ascii_case("everyone"))
        .collect();
    match sort {
        "name" => roles.sort_by_key(|r| r.name.to_lowercase()),
        "members" => roles.sort_by(|a, b| {
            member_count(&b.id)
                .cmp(&member_count(&a.id))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
        _ => roles.sort_by_key(|r| std::cmp::Reverse(r.position)),
    }
    let hoisted = roles.iter().filter(|r| r.hoist).count();
    let colored = roles
        .iter()
        .filter(|r| r.color.as_deref().map(|c| !c.is_empty()).unwrap_or(false))
        .count();
    let mentionable = roles.iter().filter(|r| r.mentionable).count();
    let mut card = Card::new(format!("🎭 Roles · {}", server.name))
        .text(format!(
            "{} role(s) · sorted by {} · {hoisted} hoisted · {colored} colored · {mentionable} mentionable",
            roles.len(),
            sort
        ))
        .color(BLUE);
    if roles.is_empty() {
        card = card.field("Roles", "This server has no custom roles yet.");
    }
    for role in roles.iter().take(20) {
        let members = member_count(&role.id);
        let color = role
            .color
            .clone()
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| "no color".to_string());
        card = card.field(
            format!(
                "{} {}",
                if role.hoist { "📌" } else { "•" },
                truncate(&role.name, 40)
            ),
            format!(
                "Position {} · {} member(s) · {} · {}{}",
                role.position,
                members,
                color,
                if role.mentionable {
                    "mentionable"
                } else {
                    "not mentionable"
                },
                if role.hoist { " · hoisted" } else { "" }
            ),
        );
    }
    if roles.len() > 20 {
        card = card.footer(format!("Showing 20 of {} roles · All In One", roles.len()));
    } else {
        card = card.footer("All In One · roles");
    }
    MessagePayload::new().card(card).buttons(vec![
        Button::action(format!("roles:refresh:{sort}"), "🔄 Refresh"),
        Button::action("members:refresh:all", "👥 Members"),
        Button::action("help:page:0", "ℹ️ Help"),
    ])
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    if parts.get(1).copied() == Some("refresh") {
        let sort = parts.get(2).copied().unwrap_or("position");
        ctx.update(build_payload(&ctx, sort)).await?;
    }
    Ok(())
}
