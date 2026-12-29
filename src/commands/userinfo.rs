use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef, User};
use crate::ui::{BLUE, MessagePayload, error_card};
use crate::util::{human_time, snowflake_time, truncate};
use anyhow::Result;
use chrono::DateTime;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "userinfo",
        about: "Show a rich profile card for a server member",
        usage: "/userinfo [person:<@user>]",
        example: "/userinfo person:@jersuxs",
        category: Category::Core,
        options: vec![CommandOptionDef::person(
            "person",
            "Who to look up (defaults to you)",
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
        let payload = build_payload(&ctx, &target).await;
        ctx.reply(payload).await?;
        Ok(())
    })
}

async fn build_payload(ctx: &Ctx, target_id: &str) -> MessagePayload {
    let member = ctx
        .server
        .as_ref()
        .and_then(|s| s.member(target_id).cloned());
    let user: Option<User> = member.as_ref().map(|m| m.user.clone()).or_else(|| {
        if target_id == ctx.user.id && !ctx.user.id.is_empty() {
            Some(ctx.user.clone())
        } else {
            None
        }
    });
    let user = match user {
        Some(user) => user,
        None => {
            let found = ctx.bot.find_user(target_id).await;
            match found {
                Some(user) => user,
                None => {
                    return MessagePayload::new().card(error_card(
                        "User not found",
                        "I couldn't find that person in this server.",
                    ));
                }
            }
        }
    };

    let account_created = snowflake_time(&user.id)
        .map(human_time)
        .unwrap_or_else(|| "Unknown".to_string());
    let account_age = snowflake_time(&user.id)
        .map(|dt| {
            let days = (chrono::Utc::now() - dt).num_days().max(0);
            format!("{days} day(s)")
        })
        .unwrap_or_else(|| "Unknown".to_string());
    let joined = member
        .as_ref()
        .and_then(|m| {
            if m.joined > 0 {
                DateTime::from_timestamp(m.joined, 0).map(human_time)
            } else {
                None
            }
        })
        .unwrap_or_else(|| "—".to_string());
    let presence = member
        .as_ref()
        .map(|m| m.presence.clone())
        .filter(|p| !p.is_empty())
        .or_else(|| user.presence.clone())
        .unwrap_or_else(|| "unknown".to_string());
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
        badges.push(format!("Tag: {}", tag.text));
    }
    if let Some(frame) = &user.frame
        && !frame.is_empty()
    {
        badges.push(format!("Frame: {frame}"));
    }
    if let Some(deco) = &user.deco
        && !deco.is_empty()
    {
        badges.push(format!("Decoration: {deco}"));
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
    let mut game_wins = 0i64;
    let mut game_losses = 0i64;
    for game in ["hangman", "tictactoe", "blackjack", "guess", "slot"] {
        if let Ok(Some(stats)) = ctx.bot.db.get_game_stats(&user.id, game).await {
            game_wins += stats.wins;
            game_losses += stats.losses;
        }
    }
    let trivia_text = match &trivia {
        Some(t) => format!(
            "Best score {} · best streak {} · accuracy {}%",
            t.best_score,
            t.best_streak,
            if t.total_asked > 0 {
                (t.total_correct * 100) / t.total_asked
            } else {
                0
            }
        ),
        None => "No games yet".to_string(),
    };
    let rps_text = match &rps {
        Some(r) => format!(
            "{}W · {}L · {}T ({}%)",
            r.wins,
            r.losses,
            r.ties,
            r.win_rate()
        ),
        None => "No games yet".to_string(),
    };

    let card = Card::new(format!("👤 {}", user.display_name()))
        .text(if user.bio.trim().is_empty() {
            "No bio set.".to_string()
        } else {
            truncate(&user.bio, 300)
        })
        .color(BLUE)
        .field("Username", format!("@{}", user.handle()))
        .field("User ID", &user.id)
        .field("Account created", account_created)
        .field("Account age", account_age)
        .field("Joined server", joined)
        .field("Presence", presence)
        .field(
            "Roles",
            if roles.is_empty() {
                "None".to_string()
            } else {
                truncate(&roles.join(", "), 300)
            },
        )
        .field("Role count", roles.len().to_string())
        .field("Bot", if user.bot { "Yes" } else { "No" })
        .field(
            "Badges",
            if badges.is_empty() {
                "None".to_string()
            } else {
                badges.join(" · ")
            },
        )
        .field(
            "Status",
            if user.status.trim().is_empty() {
                "—".to_string()
            } else {
                truncate(&user.status, 120)
            },
        )
        .field("Trivia", trivia_text)
        .field("Rock Paper Scissors", rps_text)
        .field("Game record", format!("{game_wins}W · {game_losses}L"))
        .field("Notes", notes.to_string())
        .field("Open todos", todos_open.to_string())
        .footer("All In One · user profile");

    MessagePayload::new().card(card).buttons(vec![
        Button::action(format!("userinfo:refresh:{target_id}"), "🔄 Refresh"),
        Button::action(format!("card:refresh:{target_id}"), "🖼️ Profile card"),
        Button::action("help:page:0", "ℹ️ Help"),
    ])
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    if parts.get(1).copied() == Some("refresh") {
        let target = parts.get(2).copied().unwrap_or(&ctx.user.id).to_string();
        ctx.update(build_payload(&ctx, &target).await).await?;
    }
    Ok(())
}
