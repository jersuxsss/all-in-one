use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{BLUE, MessagePayload, error_card};
use crate::util::truncate;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "roles",
        about: "List this server's roles with positions, colors and member counts",
        usage: "/roles",
        example: "/roles",
        category: Category::Core,
        options: vec![],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let payload = build_payload(&ctx);
        ctx.reply(payload).await?;
        Ok(())
    })
}

fn build_payload(ctx: &Ctx) -> MessagePayload {
    let Some(server) = ctx.server.clone() else {
        return MessagePayload::new().card(error_card(
            "This only works in a server",
            "Run /roles inside a server channel.",
        ));
    };
    let mut roles: Vec<_> = server
        .roles
        .iter()
        .filter(|r| !r.name.eq_ignore_ascii_case("everyone"))
        .collect();
    roles.sort_by_key(|r| std::cmp::Reverse(r.position));
    let mut card = Card::new(format!("🎭 Roles · {}", server.name))
        .text(format!(
            "{} role(s) in this server, highest first.",
            roles.len()
        ))
        .color(BLUE);
    if roles.is_empty() {
        card = card.field("Roles", "This server has no custom roles yet.");
    }
    for role in roles.iter().take(20) {
        let members = server
            .members
            .iter()
            .filter(|m| m.roles.contains(&role.id))
            .count();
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
                "Position {} · {} member(s) · {}",
                role.position, members, color
            ),
        );
    }
    if roles.len() > 20 {
        card = card.footer(format!("Showing 20 of {} roles · All In One", roles.len()));
    } else {
        card = card.footer("All In One · roles");
    }
    MessagePayload::new().card(card).buttons(vec![
        Button::action("roles:refresh", "🔄 Refresh"),
        Button::action("help:page:0", "ℹ️ Help"),
    ])
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    if ctx.interaction.name == "roles:refresh" {
        ctx.update(build_payload(&ctx)).await?;
    }
    Ok(())
}
