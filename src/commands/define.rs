use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, TEAL, error_card};
use crate::util::truncate;
use anyhow::Result;
use rand::seq::IndexedRandom;
use reqwest::Url;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

const RANDOM_WORDS: &[&str] = &[
    "serendipity",
    "ephemeral",
    "luminous",
    "resilient",
    "wanderlust",
    "eloquent",
    "mellifluous",
    "petrichor",
    "sonder",
    "halcyon",
    "nebulous",
    "quixotic",
    "zephyr",
    "cascade",
    "solitude",
    "euphoria",
    "paradox",
    "whimsical",
    "tenacious",
    "vivid",
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "define",
        about: "Look up a word's definition, pronunciation and examples",
        usage: "/define [word:<word>]",
        example: "/define word:serendipity",
        category: Category::Lookups,
        options: vec![CommandOptionDef::text(
            "word",
            "The English word to define (leave empty for a random word)",
            false,
        )],
        handler,
    }
}

async fn build_payload(ctx: &Ctx, word: &str) -> MessagePayload {
    if word.is_empty() {
        return MessagePayload::new()
            .card(error_card("Which word?", "Try /define word:serendipity"));
    }
    let mut url = match Url::parse("https://api.dictionaryapi.dev/api/v2/entries/en") {
        Ok(url) => url,
        Err(err) => {
            return MessagePayload::new().card(error_card(
                "Dictionary lookup failed",
                format!("Could not build the request: {err}"),
            ));
        }
    };
    if let Ok(mut segments) = url.path_segments_mut() {
        segments.push(&word.to_lowercase());
    }
    let resp = match ctx.bot.http.get(url).send().await {
        Ok(resp) => resp,
        Err(err) => {
            return MessagePayload::new().card(error_card(
                "Dictionary lookup failed",
                format!("Could not reach dictionaryapi.dev: {err}"),
            ));
        }
    };
    if !resp.status().is_success() {
        return MessagePayload::new().card(error_card(
            "No definition found",
            format!(
                "I couldn't find a definition for \"{word}\". Check the spelling and try again."
            ),
        ));
    }
    let data: Value = match resp.json().await {
        Ok(value) => value,
        Err(err) => {
            return MessagePayload::new().card(error_card(
                "Dictionary lookup failed",
                format!("Could not read the response: {err}"),
            ));
        }
    };
    let Some(entry) = data.as_array().and_then(|arr| arr.first()) else {
        return MessagePayload::new().card(error_card(
            "No definition found",
            format!("I couldn't find a definition for \"{word}\"."),
        ));
    };
    let display_word = entry
        .get("word")
        .and_then(|v| v.as_str())
        .unwrap_or(word)
        .to_string();
    let phonetic = entry
        .get("phonetic")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .or_else(|| {
            entry
                .get("phonetics")
                .and_then(|p| p.as_array())
                .and_then(|arr| {
                    arr.iter()
                        .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                        .find(|t| !t.is_empty())
                        .map(|t| t.to_string())
                })
        });
    let Some(meaning) = entry
        .get("meanings")
        .and_then(|m| m.as_array())
        .and_then(|arr| arr.first())
    else {
        return MessagePayload::new().card(error_card(
            "No definition found",
            format!("I couldn't find a definition for \"{word}\"."),
        ));
    };
    let part_of_speech = meaning
        .get("partOfSpeech")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    let Some(definition) = meaning
        .get("definitions")
        .and_then(|d| d.as_array())
        .and_then(|arr| arr.first())
    else {
        return MessagePayload::new().card(error_card(
            "No definition found",
            format!("I couldn't find a definition for \"{word}\"."),
        ));
    };
    let definition_text = definition
        .get("definition")
        .and_then(|v| v.as_str())
        .unwrap_or("No definition available.");
    let example = definition
        .get("example")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty());
    let synonyms: Vec<String> = definition
        .get("synonyms")
        .and_then(|s| s.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|s| s.as_str())
                .take(6)
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_default();
    let antonyms: Vec<String> = definition
        .get("antonyms")
        .and_then(|s| s.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|s| s.as_str())
                .take(6)
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_default();
    let meanings_count = entry
        .get("meanings")
        .and_then(|m| m.as_array())
        .map(|arr| arr.len())
        .unwrap_or(1);
    let audio = entry
        .get("phonetics")
        .and_then(|p| p.as_array())
        .and_then(|arr| {
            arr.iter()
                .filter_map(|p| p.get("audio").and_then(|a| a.as_str()))
                .find(|a| !a.is_empty())
                .map(|a| a.to_string())
        });

    let mut card = Card::new(format!("📚 {}", truncate(&display_word, 60)))
        .text(truncate(definition_text, 600))
        .color(TEAL)
        .field("Word", truncate(&display_word, 60))
        .field("Part of speech", part_of_speech)
        .field("Definition", truncate(definition_text, 600));
    if let Some(phonetic) = phonetic {
        card = card.field("Phonetic", phonetic);
    }
    if let Some(example) = example {
        card = card.field("Example", truncate(example, 240));
    }
    if !synonyms.is_empty() {
        card = card.field("Synonyms", synonyms.join(", "));
    }
    if !antonyms.is_empty() {
        card = card.field("Antonyms", antonyms.join(", "));
    }
    card = card
        .field("Meanings", meanings_count.to_string())
        .footer("dictionaryapi.dev · All In One");
    let mut buttons = vec![
        Button::primary("define:random", "🎲 Random word"),
        Button::action("help:page:6", "ℹ️ Help"),
    ];
    if let Some(audio) = audio.filter(|a| a.starts_with("http")) {
        buttons.insert(0, Button::link("🔊 Listen", audio));
    }
    if display_word.chars().count() <= 80 {
        buttons.insert(
            buttons.len().saturating_sub(1),
            Button::action(format!("define:refresh:{display_word}"), "🔄 Again"),
        );
    }
    MessagePayload::new().card(card).buttons(buttons)
}

fn random_word() -> String {
    RANDOM_WORDS
        .choose(&mut rand::rng())
        .copied()
        .unwrap_or("serendipity")
        .to_string()
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let word = ctx.arg_str("word").unwrap_or_else(random_word);
        ctx.reply(build_payload(&ctx, &word).await).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(3, ':').collect();
    match parts.get(1).copied().unwrap_or("") {
        "random" => {
            ctx.update(build_payload(&ctx, &random_word()).await)
                .await?;
        }
        "refresh" => {
            let word = parts.get(2).copied().unwrap_or("");
            ctx.update(build_payload(&ctx, word).await).await?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_definition_url_without_double_slash() {
        let mut url = Url::parse("https://api.dictionaryapi.dev/api/v2/entries/en").unwrap();
        url.path_segments_mut().unwrap().push("serendipity");
        assert_eq!(
            url.as_str(),
            "https://api.dictionaryapi.dev/api/v2/entries/en/serendipity"
        );
    }
}
