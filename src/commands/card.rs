use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::image::{ProfileCardData, render_profile_card};
use crate::model::{Button, Card, CommandOptionDef, User};
use crate::ui::{BRAND, MessagePayload, error_card};
use crate::util::{human_time, snowflake_time};
use anyhow::Result;
use chrono::DateTime;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "card",
        about: "Generate a shareable profile card image with your stats",
        usage: "/card [person:<@user>]",
        example: "/card person:@jersuxs",
        category: Category::Core,
        options: vec![CommandOptionDef::person(
            "person",
            "Who to make a card for (defaults to you)",
            false,
        )],
        handler,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let target = ctx
            .arg_person("person")
            .unwrap_or_else(|| ctx.user.id.clone());
        match build(&ctx, &target).await {
            Some((payload, png)) => {
                ctx.reply_with_image(payload, "profile-card.png", png)
                    .await?;
            }
            None => {
                ctx.reply(MessagePayload::new().card(error_card(
                    "User not found",
                    "I couldn't find that person in this server.",
                )))
                .await?;
            }
        }
        Ok(())
    })
}

async fn build(ctx: &Ctx, target_id: &str) -> Option<(MessagePayload, Vec<u8>)> {
    let member = ctx
        .server
        .as_ref()
        .and_then(|s| s.member(target_id).cloned());
    let user: Option<User> = member
        .as_ref()
        .map(|m| m.user.clone())
        .or_else(|| {
            if target_id == ctx.user.id && !ctx.user.id.is_empty() {
                Some(ctx.user.clone())
            } else {
                None
            }
        })
        .or(ctx.bot.find_user(target_id).await);
    let user = user?;

    let account_created = snowflake_time(&user.id)
        .map(human_time)
        .unwrap_or_else(|| "Unknown".to_string());
    let joined = member
        .as_ref()
        .and_then(|m| {
            if m.joined > 0 {
                DateTime::from_timestamp(m.joined, 0).map(|d| d.format("%b %d, %Y").to_string())
            } else {
                None
            }
        })
        .unwrap_or_else(|| account_created.clone());
    let presence = member
        .as_ref()
        .map(|m| m.presence.clone())
        .filter(|p| !p.is_empty())
        .or_else(|| user.presence.clone())
        .unwrap_or_else(|| "offline".to_string());
    let roles: Vec<String> = member
        .as_ref()
        .map(|m| {
            m.roles
                .iter()
                .filter_map(|rid| {
                    ctx.server
                        .as_ref()
                        .and_then(|s| s.role_name(rid))
                        .map(|n| n.to_string())
                })
                .filter(|n| !n.eq_ignore_ascii_case("everyone"))
                .take(4)
                .collect()
        })
        .unwrap_or_default();
    let mut badges: Vec<String> = Vec::new();
    if user.early {
        badges.push("Early supporter".to_string());
    }
    if user.verified {
        badges.push("Verified".to_string());
    }
    if let Some(tag) = &user.tag
        && !tag.text.is_empty()
    {
        badges.push(tag.text.clone());
    }
    if let Some(frame) = &user.frame
        && !frame.is_empty()
    {
        badges.push(format!("Frame: {frame}"));
    }
    if let Some(deco) = &user.deco
        && !deco.is_empty()
    {
        badges.push(format!("Deco: {deco}"));
    }
    let trivia = ctx.bot.db.get_trivia_score(&user.id).await.ok().flatten();
    let rps = ctx.bot.db.get_rps(&user.id).await.ok().flatten();
    let notes = ctx
        .bot
        .db
        .list_notes(&user.id)
        .await
        .map(|n| n.len())
        .unwrap_or(0);
    let todos_open = ctx
        .bot
        .db
        .list_todos(&user.id)
        .await
        .map(|t| t.iter().filter(|i| !i.done).count())
        .unwrap_or(0);

    let data = ProfileCardData {
        name: user.display_name(),
        username: user.handle(),
        bio: user.bio.clone(),
        roles,
        joined,
        presence,
        badges,
        trivia_best: trivia.as_ref().map(|t| t.best_score).unwrap_or(0),
        trivia_streak: trivia.as_ref().map(|t| t.best_streak).unwrap_or(0),
        rps_wins: rps.as_ref().map(|r| r.wins).unwrap_or(0),
        rps_losses: rps.as_ref().map(|r| r.losses).unwrap_or(0),
        rps_ties: rps.as_ref().map(|r| r.ties).unwrap_or(0),
        notes,
        todos_open,
        is_bot: user.bot,
    };
    let png = render_profile_card(&data);
    let card = Card::new(format!("🖼️ Profile Card · {}", user.display_name()))
        .text("A shareable card with profile details and All In One stats.")
        .color(BRAND)
        .footer("All In One · profile cards");
    let payload = MessagePayload::new().card(card).buttons(vec![
        Button::action(format!("card:refresh:{target_id}"), "🔄 New card"),
        Button::action(format!("userinfo:refresh:{target_id}"), "👤 User info"),
        Button::action("help:page:0", "ℹ️ Help"),
    ]);
    Some((payload, png))
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    if parts.get(1).copied() == Some("refresh") {
        let target = parts.get(2).copied().unwrap_or(&ctx.user.id).to_string();
        match build(&ctx, &target).await {
            Some((payload, png)) => {
                ctx.update_with_image(payload, "profile-card.png", png)
                    .await?;
            }
            None => {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "User not found",
                    "I couldn't find that person in this server.",
                )))
                .await?;
            }
        }
    }
    Ok(())
}
