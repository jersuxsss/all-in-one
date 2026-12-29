use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{GRAY, MessagePayload, error_card};
use crate::util::truncate;
use anyhow::Result;
use reqwest::Url;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "wiki",
        about: "Look up a topic on Wikipedia, or get a random article",
        usage: "/wiki [query:<topic>]",
        example: "/wiki query:Rust (programming language)",
        category: Category::Lookups,
        options: vec![CommandOptionDef::text(
            "query",
            "Topic to look up on Wikipedia (leave empty for a random article)",
            false,
        )],
        handler,
    }
}

async fn fetch_summary(ctx: &Ctx, title: &str) -> Result<Option<Value>, String> {
    let mut url = Url::parse("https://en.wikipedia.org/api/rest_v1/page/summary")
        .map_err(|e| e.to_string())?;
    url.path_segments_mut()
        .map_err(|_| "invalid url".to_string())?
        .push(title);
    let resp = ctx
        .bot
        .http
        .get(url)
        .send()
        .await
        .map_err(|e| format!("could not reach Wikipedia: {e}"))?;
    if !resp.status().is_success() {
        return Ok(None);
    }
    let value: Value = resp
        .json()
        .await
        .map_err(|e| format!("could not read Wikipedia response: {e}"))?;
    Ok(Some(value))
}

async fn fetch_random(ctx: &Ctx) -> Result<Option<Value>, String> {
    let resp = ctx
        .bot
        .http
        .get("https://en.wikipedia.org/api/rest_v1/page/random/summary")
        .send()
        .await
        .map_err(|e| format!("could not reach Wikipedia: {e}"))?;
    if !resp.status().is_success() {
        return Ok(None);
    }
    let value: Value = resp
        .json()
        .await
        .map_err(|e| format!("could not read Wikipedia response: {e}"))?;
    Ok(Some(value))
}

async fn search_title(ctx: &Ctx, query: &str) -> Result<Option<String>, String> {
    let resp = ctx
        .bot
        .http
        .get("https://en.wikipedia.org/w/api.php")
        .query(&[
            ("action", "query"),
            ("list", "search"),
            ("srsearch", query),
            ("format", "json"),
            ("srlimit", "1"),
        ])
        .send()
        .await
        .map_err(|e| format!("could not reach Wikipedia: {e}"))?;
    if !resp.status().is_success() {
        return Ok(None);
    }
    let value: Value = resp
        .json()
        .await
        .map_err(|e| format!("could not read Wikipedia response: {e}"))?;
    Ok(value
        .get("query")
        .and_then(|q| q.get("search"))
        .and_then(|s| s.as_array())
        .and_then(|arr| arr.first())
        .and_then(|item| item.get("title"))
        .and_then(|t| t.as_str())
        .map(|s| s.to_string()))
}

async fn build_payload(ctx: &Ctx, query: Option<&str>) -> MessagePayload {
    let query = query.unwrap_or("").trim().to_string();
    let mut summary = if query.is_empty() {
        match fetch_random(ctx).await {
            Ok(value) => value,
            Err(err) => {
                return MessagePayload::new().card(error_card("Wikipedia lookup failed", err));
            }
        }
    } else {
        let direct = query.replace(' ', "_");
        let mut summary = match fetch_summary(ctx, &direct).await {
            Ok(value) => value,
            Err(err) => {
                return MessagePayload::new().card(error_card("Wikipedia lookup failed", err));
            }
        };
        if summary.is_none() {
            match search_title(ctx, &query).await {
                Ok(Some(title)) => {
                    summary = fetch_summary(ctx, &title.replace(' ', "_"))
                        .await
                        .unwrap_or(None);
                }
                Ok(None) => {}
                Err(err) => {
                    return MessagePayload::new().card(error_card("Wikipedia lookup failed", err));
                }
            }
        }
        summary
    };
    let Some(summary) = summary.take() else {
        return MessagePayload::new().card(error_card(
            "No Wikipedia article found",
            format!("I couldn't find an article for \"{query}\". Try a different spelling or a more specific topic."),
        ));
    };
    let title = summary
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or(&query)
        .to_string();
    let extract = summary
        .get("extract")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let description = summary
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let page_url = summary
        .get("content_urls")
        .and_then(|c| c.get("desktop"))
        .and_then(|d| d.get("page"))
        .and_then(|p| p.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("https://en.wikipedia.org/wiki/{}", query.replace(' ', "_")));
    let page_type = summary
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("standard")
        .to_string();
    let words = extract.split_whitespace().count();
    let reading_seconds = ((words as f64 / 200.0) * 60.0).ceil() as i64;
    let mut card = Card::new(format!("📖 {}", truncate(&title, 80)))
        .text(if extract.trim().is_empty() {
            "No summary available for this article.".to_string()
        } else {
            truncate(&extract, 700)
        })
        .color(GRAY)
        .url(page_url.clone())
        .field("Title", truncate(&title, 80));
    if !description.is_empty() {
        card = card.field("Description", truncate(&description, 160));
    }
    card = card
        .field("Type", page_type)
        .field("Summary length", format!("{words} words"))
        .field(
            "Reading time",
            if reading_seconds <= 60 {
                "Under a minute".to_string()
            } else {
                format!("About {} min", (reading_seconds + 59) / 60)
            },
        )
        .field("Language", "English")
        .field("Source", "Wikipedia")
        .footer("All In One · Wikipedia");
    let mut buttons = vec![
        Button::link("📖 Read on Wikipedia", page_url),
        Button::primary("wiki:random", "🎲 Random"),
        Button::action("help:page:6", "ℹ️ Help"),
    ];
    if !query.is_empty() && query.chars().count() <= 80 {
        buttons.insert(
            2,
            Button::action(format!("wiki:refresh:{query}"), "🔄 Refresh"),
        );
    }
    MessagePayload::new().card(card).buttons(buttons)
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let query = ctx.arg_str("query");
        ctx.reply(build_payload(&ctx, query.as_deref()).await)
            .await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(3, ':').collect();
    match parts.get(1).copied().unwrap_or("") {
        "random" => {
            ctx.update(build_payload(&ctx, None).await).await?;
        }
        "refresh" => {
            let query = parts.get(2).copied().unwrap_or("");
            ctx.update(build_payload(&ctx, Some(query)).await).await?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_summary_url_without_double_slash() {
        let mut url = Url::parse("https://en.wikipedia.org/api/rest_v1/page/summary").unwrap();
        url.path_segments_mut()
            .unwrap()
            .push("Rust_(programming_language)");
        assert_eq!(
            url.as_str(),
            "https://en.wikipedia.org/api/rest_v1/page/summary/Rust_(programming_language)"
        );
    }
}
