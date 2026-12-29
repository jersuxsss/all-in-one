use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, PURPLE, error_card};
use crate::util::{format_int, truncate};
use anyhow::Result;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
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

fn error_payload(title: &str, text: String) -> MessagePayload {
    MessagePayload::new()
        .card(error_card(title, text))
        .buttons(vec![Button::action("help:page:6", "ℹ️ Help")])
}

async fn build_payload(ctx: &Ctx, raw_query: &str) -> MessagePayload {
    let query = raw_query.trim().trim_matches('/').to_string();
    if query.is_empty() {
        return error_payload(
            "What should I look up?",
            "Try /github query:rust-lang/rust or /github query:torvalds".to_string(),
        );
    }
    let is_repo = query.contains('/');
    let url = if is_repo {
        let mut parts = query.splitn(2, '/');
        let owner = parts.next().unwrap_or("").trim();
        let repo = parts.next().unwrap_or("").trim();
        if owner.is_empty() || repo.is_empty() || repo.contains('/') {
            return error_payload(
                "That repository name doesn't look right",
                "Use owner/repo, like /github query:rust-lang/rust".to_string(),
            );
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
            return error_payload(
                "GitHub lookup failed",
                format!("Could not reach GitHub: {err}"),
            );
        }
    };
    let status = response.status();
    let data: Value = response.json().await.unwrap_or(Value::Null);
    if status.as_u16() == 404 {
        return error_payload(
            "Not found on GitHub",
            format!("I couldn't find \"{query}\". Check the spelling."),
        );
    }
    if status.as_u16() == 403 {
        return error_payload(
            "GitHub rate limit reached",
            "GitHub is limiting requests right now. Try again in a few minutes.".to_string(),
        );
    }
    if !status.is_success() {
        return error_payload(
            "GitHub lookup failed",
            format!("GitHub answered with status {}.", status.as_u16()),
        );
    }
    let encoded = STANDARD.encode(query.as_bytes());
    let refresh = Button::action(format!("github:refresh:{encoded}"), "🔄 Refresh");
    let help = Button::action("help:page:6", "ℹ️ Help");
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
        let watchers = data
            .get("subscribers_count")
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
        let default_branch = str_field(&data, "default_branch");
        let homepage = str_field(&data, "homepage");
        let visibility = data
            .get("visibility")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                if data
                    .get("private")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                {
                    "private".to_string()
                } else {
                    "public".to_string()
                }
            });
        let topics: Vec<String> = data
            .get("topics")
            .and_then(|t| t.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|t| t.as_str())
                    .take(8)
                    .map(|t| t.to_string())
                    .collect()
            })
            .unwrap_or_default();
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
            .field("Open issues", format_int(issues))
            .field("Watchers", format_int(watchers))
            .field("Visibility", visibility);
        if !language.is_empty() {
            card = card.field("Language", language);
        }
        if !license.is_empty() && license != "NOASSERTION" {
            card = card.field("License", license);
        }
        if !default_branch.is_empty() {
            card = card.field("Default branch", default_branch);
        }
        if !topics.is_empty() {
            card = card.field("Topics", topics.join(", "));
        }
        if !homepage.is_empty() {
            card = card.field("Homepage", truncate(&homepage, 100));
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
        let mut buttons = vec![refresh, help];
        if !html_url.is_empty() {
            buttons.insert(0, Button::link("Open on GitHub", html_url));
        }
        MessagePayload::new().card(card).buttons(buttons)
    } else {
        let login = str_field(&data, "login");
        let name = str_field(&data, "name");
        let bio = str_field(&data, "bio");
        let company = str_field(&data, "company");
        let location = str_field(&data, "location");
        let blog = str_field(&data, "blog");
        let twitter = str_field(&data, "twitter_username");
        let account_type = str_field(&data, "type");
        let followers = data.get("followers").and_then(|v| v.as_i64()).unwrap_or(0);
        let following = data.get("following").and_then(|v| v.as_i64()).unwrap_or(0);
        let repos = data
            .get("public_repos")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let gists = data
            .get("public_gists")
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
            .field("Public repos", format_int(repos))
            .field("Public gists", format_int(gists));
        if !account_type.is_empty() {
            card = card.field("Account type", account_type);
        }
        if !company.is_empty() {
            card = card.field("Company", company);
        }
        if !location.is_empty() {
            card = card.field("Location", location);
        }
        if !blog.is_empty() {
            card = card.field("Website", truncate(&blog, 100));
        }
        if !twitter.is_empty() {
            card = card.field("Twitter", format!("@{twitter}"));
        }
        if !created.is_empty() {
            card = card.field("Joined", created);
        }
        card = card.footer("GitHub · All In One");
        let mut buttons = vec![refresh, help];
        if !html_url.is_empty() {
            buttons.insert(0, Button::link("Open on GitHub", html_url));
        }
        MessagePayload::new().card(card).buttons(buttons)
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let query = ctx.arg_str("query").unwrap_or_default();
        ctx.reply(build_payload(&ctx, &query).await).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(3, ':').collect();
    if parts.get(1).copied() == Some("refresh")
        && let Some(encoded) = parts.get(2).copied()
        && let Ok(bytes) = STANDARD.decode(encoded.as_bytes())
    {
        let query = String::from_utf8_lossy(&bytes).to_string();
        ctx.update(build_payload(&ctx, &query).await).await?;
    }
    Ok(())
}
