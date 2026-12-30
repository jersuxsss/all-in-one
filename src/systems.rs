use crate::bot::Bot;
use crate::ctx::Ctx;
use crate::model::{Button, Card, Form, FormField, Member};
use crate::siteconfig::{ServerConfig, VerificationSettings};
use crate::ui::{BRAND, GREEN, MessagePayload, error_card, success_card};
use anyhow::Result;
use rand::RngExt;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::warn;

const CHALLENGE_TTL_SECONDS: i64 = 600;
const MAX_ATTEMPTS: u8 = 3;

#[derive(Debug, Clone)]
pub struct VerificationChallenge {
    pub server_id: String,
    pub user_id: String,
    pub level: u8,
    pub answer: String,
    pub question: String,
    pub attempts: u8,
    pub expires_at: i64,
    pub role_id: String,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn challenge_key(server_id: &str, user_id: &str) -> String {
    format!("{server_id}:{user_id}")
}

fn server_id_of(ctx: &Ctx) -> Option<String> {
    ctx.interaction
        .server_id
        .clone()
        .or_else(|| ctx.server.as_ref().map(|server| server.id.clone()))
        .filter(|id| !id.is_empty())
}

fn apply_vars(template: &str, username: &str, server_name: &str, member_count: usize) -> String {
    template
        .replace("{user}", &format!("@{username}"))
        .replace("{username}", &format!("@{username}"))
        .replace("{server}", server_name)
        .replace("{member_count}", &member_count.to_string())
}

fn normalize_answer(level: u8, raw: &str) -> String {
    if level == 2 {
        raw.trim()
            .trim_start_matches('+')
            .parse::<i64>()
            .map(|value| value.to_string())
            .unwrap_or_else(|_| raw.trim().to_string())
    } else {
        raw.trim().replace(' ', "").to_uppercase()
    }
}

fn answer_matches(level: u8, expected: &str, raw: &str) -> bool {
    let expected = expected.trim();
    if expected.is_empty() {
        return false;
    }
    let expected = if level == 2 {
        expected.to_string()
    } else {
        expected.to_uppercase()
    };
    normalize_answer(level, raw) == expected
}

fn level_label(level: u8) -> &'static str {
    match level {
        1 => "Level 1 · One-click",
        2 => "Level 2 · Math challenge",
        _ => "Level 3 · Image captcha",
    }
}

fn build_challenge(
    server_id: &str,
    user_id: &str,
    settings: &VerificationSettings,
) -> VerificationChallenge {
    let level = settings.level.clamp(1, 3);
    let mut rng = rand::rng();
    let (answer, question) = match level {
        1 => (String::new(), String::new()),
        2 => {
            let a = rng.random_range(2..=12);
            let b = rng.random_range(2..=12);
            (format!("{}", a + b), format!("What is {a} + {b}?"))
        }
        _ => {
            const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
            let code: String = (0..5)
                .map(|_| ALPHABET[rng.random_range(0..ALPHABET.len())] as char)
                .collect();
            (code, "Type the 5 characters shown in the image.".into())
        }
    };
    VerificationChallenge {
        server_id: server_id.to_string(),
        user_id: user_id.to_string(),
        level,
        answer,
        question,
        attempts: 0,
        expires_at: now() + CHALLENGE_TTL_SECONDS,
        role_id: settings.role_id.trim().to_string(),
    }
}

async fn store_challenge_async(bot: &Arc<Bot>, challenge: VerificationChallenge) {
    let key = challenge_key(&challenge.server_id, &challenge.user_id);
    let mut map = bot.verification.write().await;
    map.retain(|_, item| item.expires_at > now());
    map.insert(key, challenge);
}

async fn take_challenge(
    bot: &Arc<Bot>,
    server_id: &str,
    user_id: &str,
) -> Option<VerificationChallenge> {
    let key = challenge_key(server_id, user_id);
    bot.verification.write().await.remove(&key)
}

async fn peek_challenge(
    bot: &Arc<Bot>,
    server_id: &str,
    user_id: &str,
) -> Option<VerificationChallenge> {
    let key = challenge_key(server_id, user_id);
    bot.verification
        .read()
        .await
        .get(&key)
        .filter(|item| item.expires_at > now())
        .cloned()
}

async fn member_has_role(bot: &Arc<Bot>, server_id: &str, user_id: &str, role_id: &str) -> bool {
    if role_id.is_empty() {
        return false;
    }
    let servers = bot.servers.read().await;
    servers
        .get(server_id)
        .and_then(|server| server.member(user_id))
        .map(|member| member.roles.iter().any(|role| role == role_id))
        .unwrap_or(false)
}

async fn grant_role(ctx: &Ctx, server_id: &str, role_id: &str) -> Result<(), String> {
    if role_id.is_empty() {
        return Err("The verified role is not configured.".to_string());
    }
    ctx.bot
        .api
        .add_member_role(server_id, &ctx.user.id, role_id)
        .await
        .map_err(|err| {
            warn!("verification role assignment failed for {server_id}/{}: {err:#}", ctx.user.id);
            "Could not assign the verified role. Ask a server admin to check the bot's role permissions and the verified role.".to_string()
        })?;
    let mut servers = ctx.bot.servers.write().await;
    if let Some(server) = servers.get_mut(server_id)
        && let Some(member) = server.members.iter_mut().find(|m| m.user.id == ctx.user.id)
        && !member.roles.iter().any(|role| role == role_id)
    {
        member.roles.push(role_id.to_string());
    }
    Ok(())
}

async fn reply_retry(ctx: &Ctx, title: &str, text: &str) -> Result<()> {
    let payload = MessagePayload::new()
        .card(error_card(title, text))
        .buttons(vec![Button::primary("verify:start", "Try again")])
        .private(true);
    ctx.reply(payload).await?;
    Ok(())
}

async fn begin_verification(ctx: &Ctx, server_id: &str, config: &ServerConfig) -> Result<()> {
    let settings = &config.verification;
    if !settings.enabled {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "Verification is not enabled",
            "This server has not enabled verification yet. Ask a server admin to configure it in the dashboard.",
        )))
        .await?;
        return Ok(());
    }
    if settings.role_id.trim().is_empty() {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "Verification is not ready",
            "No verified role has been configured yet. Ask a server admin to finish setup in the dashboard.",
        )))
        .await?;
        return Ok(());
    }
    if member_has_role(&ctx.bot, server_id, &ctx.user.id, &settings.role_id).await {
        ctx.reply_private(MessagePayload::new().card(success_card(
            "Already verified",
            "You already have the verified role in this server.",
        )))
        .await?;
        return Ok(());
    }
    let challenge = build_challenge(server_id, &ctx.user.id, settings);
    match challenge.level {
        1 => match grant_role(ctx, server_id, &challenge.role_id).await {
            Ok(()) => {
                ctx.reply_private(MessagePayload::new().card(success_card(
                    "Verified",
                    "You are verified and the role has been added to your account.",
                )))
                .await?;
            }
            Err(message) => {
                ctx.reply_private(
                    MessagePayload::new().card(error_card("Verification failed", message)),
                )
                .await?;
            }
        },
        2 => {
            store_challenge_async(&ctx.bot, challenge.clone()).await;
            let form = Form {
                id: "verify:answer".to_string(),
                title: "Verification challenge".to_string(),
                fields: vec![FormField {
                    id: "answer".to_string(),
                    label: challenge.question.clone(),
                    long: false,
                }],
            };
            ctx.reply(MessagePayload::new().form(form).private(true))
                .await?;
        }
        _ => {
            store_challenge_async(&ctx.bot, challenge.clone()).await;
            let png = crate::image::render_captcha(&challenge.answer);
            let card = Card::new("🛡️ Security check")
                .text("Type the characters shown in the image to verify your account. You have 10 minutes.")
                .color(BRAND)
                .field("Level", level_label(3))
                .footer("All In One · Verification");
            let payload = MessagePayload::new()
                .card(card)
                .buttons(vec![Button::primary("verify:code", "Enter code")])
                .private(true);
            ctx.reply_with_image(payload, "captcha.png", png).await?;
        }
    }
    Ok(())
}

pub async fn verify_command(ctx: Ctx) -> Result<()> {
    let Some(server_id) = server_id_of(&ctx) else {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "Use this in a server",
            "Run /verify inside the server where you want to verify.",
        )))
        .await?;
        return Ok(());
    };
    let config = ctx.bot.server_config(&server_id).await;
    begin_verification(&ctx, &server_id, &config).await?;
    Ok(())
}

pub async fn on_verify_component(ctx: Ctx) -> Result<()> {
    let name = ctx.interaction.name.as_str();
    let Some(server_id) = server_id_of(&ctx) else {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "Verification unavailable",
            "Verification must be started inside a server.",
        )))
        .await?;
        return Ok(());
    };
    let config = ctx.bot.server_config(&server_id).await;
    match name {
        "verify:start" => {
            begin_verification(&ctx, &server_id, &config).await?;
        }
        "verify:code" => {
            if peek_challenge(&ctx.bot, &server_id, &ctx.user.id)
                .await
                .is_none()
            {
                reply_retry(
                    &ctx,
                    "Verification expired",
                    "Your verification session expired. Start again to get a new challenge.",
                )
                .await?;
                return Ok(());
            }
            let form = Form {
                id: "verify:answer".to_string(),
                title: "Image captcha".to_string(),
                fields: vec![FormField {
                    id: "answer".to_string(),
                    label: "Enter the 5 characters from the image".to_string(),
                    long: false,
                }],
            };
            ctx.reply(MessagePayload::new().form(form).private(true))
                .await?;
        }
        _ => {}
    }
    Ok(())
}

pub async fn on_verify_form(ctx: Ctx) -> Result<()> {
    let Some(server_id) = server_id_of(&ctx) else {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "Verification unavailable",
            "Verification must be completed inside a server.",
        )))
        .await?;
        return Ok(());
    };
    let Some(mut challenge) = take_challenge(&ctx.bot, &server_id, &ctx.user.id).await else {
        reply_retry(
            &ctx,
            "Verification expired",
            "Your verification session expired. Start again to get a new challenge.",
        )
        .await?;
        return Ok(());
    };
    if challenge.expires_at <= now() {
        reply_retry(
            &ctx,
            "Verification expired",
            "Your verification session expired. Start again to get a new challenge.",
        )
        .await?;
        return Ok(());
    }
    let raw = ctx
        .arg_str("answer")
        .or_else(|| ctx.arg_str("code"))
        .or_else(|| ctx.arg_str("text"))
        .unwrap_or_default();
    if answer_matches(challenge.level, &challenge.answer, &raw) {
        match grant_role(&ctx, &server_id, &challenge.role_id).await {
            Ok(()) => {
                ctx.reply_private(MessagePayload::new().card(success_card(
                    "Verified",
                    "You are verified and the role has been added to your account.",
                )))
                .await?;
            }
            Err(message) => {
                ctx.reply_private(
                    MessagePayload::new().card(error_card("Verification failed", message)),
                )
                .await?;
            }
        }
        return Ok(());
    }
    challenge.attempts = challenge.attempts.saturating_add(1);
    if challenge.attempts >= MAX_ATTEMPTS {
        reply_retry(
            &ctx,
            "Too many attempts",
            "You entered too many incorrect answers. Start again to get a new challenge.",
        )
        .await?;
    } else {
        let remaining = MAX_ATTEMPTS.saturating_sub(challenge.attempts);
        store_challenge_async(&ctx.bot, challenge).await;
        ctx.reply_private(
            MessagePayload::new()
                .card(error_card(
                    "Incorrect answer",
                    format!("That answer is not correct. You have {remaining} attempt(s) left."),
                ))
                .buttons(vec![Button::primary("verify:start", "Try again")])
                .private(true),
        )
        .await?;
    }
    Ok(())
}

pub async fn on_member_join(bot: &Arc<Bot>, server_id: &str, member: &Member) {
    if member.user.id.is_empty() || member.user.bot {
        return;
    }
    let config = bot.server_config(server_id).await;
    let (server_name, member_count) = {
        let servers = bot.servers.read().await;
        match servers.get(server_id) {
            Some(server) => (server.name.clone(), server.members.len()),
            None => (server_id.to_string(), 0),
        }
    };
    let username = member.user.handle();
    if config.verification.enabled
        && !config.verification.channel_id.trim().is_empty()
        && !config.verification.role_id.trim().is_empty()
        && !member
            .roles
            .iter()
            .any(|role| role == &config.verification.role_id)
    {
        let text = apply_vars(
            &config.verification.message,
            &username,
            &server_name,
            member_count,
        );
        let card = Card::new("🛡️ Verification")
            .text(text)
            .color(BRAND)
            .field("Level", level_label(config.verification.level))
            .field(
                "How to verify",
                "Press the button below and follow the prompt.",
            )
            .footer("All In One · Verification");
        let payload = MessagePayload::new()
            .card(card)
            .buttons(vec![Button::primary("verify:start", "✅ Verify")]);
        if let Err(err) = bot
            .api
            .send_message(&config.verification.channel_id, &payload)
            .await
        {
            warn!("could not send verification prompt in {server_id}: {err:#}");
        }
    }
    if config.welcome.enabled && !config.welcome.channel_id.trim().is_empty() {
        let text = apply_vars(
            &config.welcome.message,
            &username,
            &server_name,
            member_count,
        );
        let card = Card::new("👋 Welcome")
            .text(text)
            .color(GREEN)
            .field("Member", format!("@{username}"))
            .field("Server", &server_name)
            .footer("All In One · Welcome");
        let payload = MessagePayload::new().card(card);
        if let Err(err) = bot
            .api
            .send_message(&config.welcome.channel_id, &payload)
            .await
        {
            warn!("could not send welcome message in {server_id}: {err:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(level: u8) -> VerificationSettings {
        VerificationSettings {
            enabled: true,
            level,
            role_id: " role-1 ".into(),
            channel_id: " chan-1 ".into(),
            message: "Verify".into(),
        }
    }

    #[test]
    fn applies_welcome_template_variables() {
        let text = apply_vars(
            "Welcome {user} ({username}) to {server} — member #{member_count}",
            "iker",
            "All In One HQ",
            42,
        );
        assert_eq!(text, "Welcome @iker (@iker) to All In One HQ — member #42");
    }

    #[test]
    fn builds_challenges_for_all_levels() {
        let one = build_challenge("s1", "u1", &settings(1));
        assert_eq!(one.level, 1);
        assert!(one.answer.is_empty());
        assert_eq!(one.role_id, "role-1");
        assert!(one.expires_at > now());
        assert_eq!(one.attempts, 0);

        let two = build_challenge("s1", "u1", &settings(2));
        assert_eq!(two.level, 2);
        let expected: i64 = two
            .question
            .trim_start_matches("What is ")
            .trim_end_matches('?')
            .split(" + ")
            .map(|part| part.parse::<i64>().unwrap())
            .sum();
        assert_eq!(two.answer, expected.to_string());

        let three = build_challenge("s1", "u1", &settings(3));
        assert_eq!(three.level, 3);
        assert_eq!(three.answer.len(), 5);
        assert!(
            three
                .answer
                .chars()
                .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit())
        );
    }

    #[test]
    fn matches_math_and_captcha_answers_loosely() {
        assert!(answer_matches(2, "14", " 14 "));
        assert!(answer_matches(2, "14", "+14"));
        assert!(answer_matches(2, "14", "014"));
        assert!(!answer_matches(2, "14", "15"));
        assert!(answer_matches(3, "A7K2Q", " a7 k2q "));
        assert!(answer_matches(3, "A7K2Q", "A7K2Q"));
        assert!(!answer_matches(3, "A7K2Q", "A7K2P"));
        assert!(!answer_matches(1, "", ""));
    }
}
