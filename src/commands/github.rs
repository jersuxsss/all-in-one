use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, PURPLE, error_card};
use crate::util::{format_int, truncate};
use anyhow::Result;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "github",
        about: "Look up a GitHub user or repository",
        usage: "/github query:<user or owner/repo>",
        example: "/github query:rust-lang/rust",
        category: Category::Lookups,
        options: vec![CommandOptionDef::text(
            "query",
            "A GitHub username or owner/repo",
            true,
        )],
        handler,
    }
}

fn short_date(value: &str) -> String {
    value.chars().take(10).collect()
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string()
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let query = ctx.arg_str("query").unwrap_or_default();
        if query.is_empty() {
            ctx.reply(MessagePayload::new().card(error_card(
                "What should I look up?",
                "Try /github query:rust-lang/rust or /github query:torvalds",
            )))
            .await?;
            return Ok(());
        }
        let query = query.trim().trim_matches('/').to_string();
        let is_repo = query.contains('/');
        let url = if is_repo {
            let mut parts = query.splitn(2, '/');
            let owner = parts.next().unwrap_or("").trim();
            let repo = parts.next().unwrap_or("").trim();
            if owner.is_empty() || repo.is_empty() || repo.contains('/') {
                ctx.reply(MessagePayload::new().card(error_card(
                    "That repository name doesn't look right",
                    "Use owner/repo, like /github query:rust-lang/rust",
                )))
                .await?;
                return Ok(());
            }
            format!("https://api.github.com/repos/{owner}/{repo}")
        } else {
            format!("https://api.github.com/users/{query}")
        };
        let response = ctx
            .bot
            .http
            .get(&url)
            .header("User-Agent", "AllInOneBot")
            .header("Accept", "application/vnd.github+json")
            .send()
            .await;
        let response = match response {
            Ok(r) => r,
            Err(err) => {
                ctx.reply(MessagePayload::new().card(error_card(
                    "GitHub lookup failed",
                    format!("Could not reach GitHub: {err}"),
                )))
                .await?;
                return Ok(());
            }
        };
        let status = response.status();
        let data: Value = response.json().await.unwrap_or(Value::Null);
        if status.as_u16() == 404 {
            ctx.reply(MessagePayload::new().card(error_card(
                "Not found on GitHub",
                format!("I couldn't find \"{query}\". Check the spelling."),
            )))
            .await?;
            return Ok(());
        }
        if status.as_u16() == 403 {
            ctx.reply(MessagePayload::new().card(error_card(
                "GitHub rate limit reached",
                "GitHub is limiting requests right now. Try again in a few minutes.",
            )))
            .await?;
            return Ok(());
        }
        if !status.is_success() {
            ctx.reply(MessagePayload::new().card(error_card(
                "GitHub lookup failed",
                format!("GitHub answered with status {}.", status.as_u16()),
            )))
            .await?;
            return Ok(());
        }
        if is_repo {
            let full_name = str_field(&data, "full_name");
            let description = str_field(&data, "description");
            let stars = data
                .get("stargazers_count")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let forks = data
                .get("forks_count")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let issues = data
                .get("open_issues_count")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let language = str_field(&data, "language");
            let license = data
                .get("license")
                .and_then(|l| l.get("spdx_id"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let created = short_date(&str_field(&data, "created_at"));
            let pushed = short_date(&str_field(&data, "pushed_at"));
            let html_url = str_field(&data, "html_url");
            let archived = data
                .get("archived")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let mut card = Card::new(format!("🐙 GitHub · {full_name}"))
                .text(if description.is_empty() {
                    "No description provided.".to_string()
                } else {
                    truncate(&description, 300)
                })
                .color(PURPLE)
                .field("Repository", full_name.clone())
                .field("Stars", format_int(stars))
                .field("Forks", format_int(forks))
                .field("Open issues", format_int(issues));
            if !language.is_empty() {
                card = card.field("Language", language);
            }
            if !license.is_empty() && license != "NOASSERTION" {
                card = card.field("License", license);
            }
            if !created.is_empty() {
                card = card.field("Created", created);
            }
            if !pushed.is_empty() {
                card = card.field("Last push", pushed);
            }
            if archived {
                card = card.field("Status", "Archived");
            }
            card = card.footer("GitHub · All In One");
            let mut buttons = vec![Button::action("help:page:6", "ℹ️ Help")];
            if !html_url.is_empty() {
                buttons.insert(0, Button::link("Open on GitHub", html_url));
            }
            ctx.reply(MessagePayload::new().card(card).buttons(buttons))
                .await?;
        } else {
            let login = str_field(&data, "login");
            let name = str_field(&data, "name");
            let bio = str_field(&data, "bio");
            let company = str_field(&data, "company");
            let location = str_field(&data, "location");
            let followers = data.get("followers").and_then(|v| v.as_i64()).unwrap_or(0);
            let following = data.get("following").and_then(|v| v.as_i64()).unwrap_or(0);
            let repos = data
                .get("public_repos")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let created = short_date(&str_field(&data, "created_at"));
            let html_url = str_field(&data, "html_url");
            let title = if name.is_empty() {
                format!("🐙 GitHub · {login}")
            } else {
                format!("🐙 GitHub · {name}")
            };
            let mut card = Card::new(title)
                .text(if bio.is_empty() {
                    format!("GitHub profile of @{login}.")
                } else {
                    truncate(&bio, 300)
                })
                .color(PURPLE)
                .field("Username", format!("@{login}"))
                .field("Followers", format_int(followers))
                .field("Following", format_int(following))
                .field("Public repos", format_int(repos));
            if !company.is_empty() {
                card = card.field("Company", company);
            }
            if !location.is_empty() {
                card = card.field("Location", location);
            }
            if !created.is_empty() {
                card = card.field("Joined", created);
            }
            card = card.footer("GitHub · All In One");
            let mut buttons = vec![Button::action("help:page:6", "ℹ️ Help")];
            if !html_url.is_empty() {
                buttons.insert(0, Button::link("Open on GitHub", html_url));
            }
            ctx.reply(MessagePayload::new().card(card).buttons(buttons))
                .await?;
        }
        Ok(())
    })
}
