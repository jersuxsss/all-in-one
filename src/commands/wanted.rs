use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::image::render_wanted;
use crate::model::{Button, Card, CommandOptionDef, User};
use crate::ui::{AMBER, MessagePayload, error_card};
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

const DEFAULT_REWARD: &str = "$1,000,000";

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "wanted",
        about: "Generate a western wanted poster image for someone",
        usage: "/wanted [person:<@user>] [reward:<amount>]",
        example: "/wanted person:@jersuxs reward:$1,000,000",
        category: Category::QuickFun,
        options: vec![
            CommandOptionDef::person(
                "person",
                "Who to put on the poster (defaults to you)",
                false,
            ),
            CommandOptionDef::text("reward", "Reward text (default $1,000,000)", false),
        ],
        handler,
    }
}

async fn find_user(ctx: &Ctx, target_id: &str) -> Option<User> {
    let member = ctx
        .server
        .as_ref()
        .and_then(|s| s.member(target_id).cloned());
    member
        .as_ref()
        .map(|m| m.user.clone())
        .or_else(|| {
            if target_id == ctx.user.id && !ctx.user.id.is_empty() {
                Some(ctx.user.clone())
            } else {
                None
            }
        })
        .or(ctx.bot.find_user(target_id).await)
}

async fn build(ctx: &Ctx, target_id: &str, reward: &str) -> Option<(MessagePayload, Vec<u8>)> {
    let user = find_user(ctx, target_id).await?;
    let name = user.display_name();
    let handle = user.handle();
    let reward = if reward.trim().is_empty() {
        DEFAULT_REWARD.to_string()
    } else {
        reward.trim().to_string()
    };
    let png = render_wanted(&name, &handle, &reward);
    let card = Card::new(format!("🤠 Wanted Poster · {name}"))
        .text(format!("A wanted poster for {name}."))
        .color(AMBER)
        .field("Name", name)
        .field("Handle", format!("@{handle}"))
        .field("Reward", reward.clone())
        .footer("All In One · wanted posters");
    let payload = MessagePayload::new().card(card).buttons(vec![
        Button::action(
            format!("wanted:refresh:{target_id}:{reward}"),
            "🔄 New poster",
        ),
        Button::action("help:page:3", "ℹ️ Help"),
    ]);
    Some((payload, png))
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let target = ctx
            .arg_person("person")
            .unwrap_or_else(|| ctx.user.id.clone());
        let reward = ctx
            .arg_str("reward")
            .unwrap_or_else(|| DEFAULT_REWARD.to_string());
        if reward.chars().count() > 30 {
            ctx.reply(MessagePayload::new().card(error_card(
                "That reward is too long",
                "Keep the reward under 30 characters, like $1,000,000.",
            )))
            .await?;
            return Ok(());
        }
        match build(&ctx, &target, &reward).await {
            Some((payload, png)) => {
                ctx.reply_with_image(payload, "wanted.png", png).await?;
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

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(4, ':').collect();
    if parts.get(1).copied() == Some("refresh") {
        let target = parts.get(2).copied().unwrap_or(&ctx.user.id).to_string();
        let reward = parts.get(3).copied().unwrap_or(DEFAULT_REWARD).to_string();
        match build(&ctx, &target, &reward).await {
            Some((payload, png)) => {
                ctx.update_with_image(payload, "wanted.png", png).await?;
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
