use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, PURPLE};
use anyhow::Result;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

const WORDS: &[&str] = &[
    "lorem",
    "ipsum",
    "dolor",
    "sit",
    "amet",
    "consectetur",
    "adipiscing",
    "elit",
    "sed",
    "do",
    "eiusmod",
    "tempor",
    "incididunt",
    "ut",
    "labore",
    "et",
    "dolore",
    "magna",
    "aliqua",
    "enim",
    "ad",
    "minim",
    "veniam",
    "quis",
    "nostrud",
    "exercitation",
    "ullamco",
    "laboris",
    "nisi",
    "aliquip",
    "ex",
    "ea",
    "commodo",
    "consequat",
    "duis",
    "aute",
    "irure",
    "in",
    "reprehenderit",
    "voluptate",
    "velit",
    "esse",
    "cillum",
    "eu",
    "fugiat",
    "nulla",
    "pariatur",
    "excepteur",
    "sint",
    "occaecat",
    "cupidatat",
    "non",
    "proident",
    "sunt",
    "culpa",
    "qui",
    "officia",
    "deserunt",
    "mollit",
    "anim",
    "id",
    "est",
    "laborum",
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "lorem",
        about: "Generate classic lorem ipsum filler text",
        usage: "/lorem [paragraphs:<1-5>]",
        example: "/lorem paragraphs:2",
        category: Category::Text,
        options: vec![CommandOptionDef::number(
            "paragraphs",
            "How many paragraphs (1-5, default 1)",
            false,
        )],
        handler,
    }
}

pub fn generate(paragraphs: usize) -> Vec<String> {
    let mut rng = rand::rng();
    let mut out = Vec::new();
    for p in 0..paragraphs {
        let mut sentences: Vec<String> = Vec::new();
        if p == 0 {
            sentences.push("Lorem ipsum dolor sit amet, consectetur adipiscing elit.".to_string());
        }
        let count = rng.random_range(3..=5);
        for _ in 0..count {
            let len = rng.random_range(8..=14);
            let mut sentence = String::new();
            for i in 0..len {
                let word = WORDS[rng.random_range(0..WORDS.len())];
                if i == 0 {
                    let mut chars = word.chars();
                    if let Some(first) = chars.next() {
                        sentence.extend(first.to_uppercase());
                        sentence.push_str(chars.as_str());
                    }
                } else {
                    sentence.push(' ');
                    sentence.push_str(word);
                }
            }
            sentence.push('.');
            sentences.push(sentence);
        }
        out.push(sentences.join(" "));
    }
    out
}

fn payload(paragraphs: usize) -> MessagePayload {
    let paragraphs = paragraphs.clamp(1, 5);
    let texts = generate(paragraphs);
    let mut card = Card::new("📜 Lorem Ipsum")
        .text(format!(
            "{} paragraph{} of classic filler text.",
            paragraphs,
            if paragraphs == 1 { "" } else { "s" }
        ))
        .color(PURPLE);
    for (i, text) in texts.iter().enumerate() {
        card = card.field(format!("Paragraph {}", i + 1), text);
    }
    card = card.footer("All In One · lorem ipsum");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("lorem:again:{paragraphs}"), "🔁 More lorem"),
        Button::action("help:page:5", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let paragraphs = ctx.arg_i64("paragraphs").unwrap_or(1).clamp(1, 5) as usize;
        ctx.reply(payload(paragraphs)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    if parts.get(1).copied() == Some("again") {
        let paragraphs = parts
            .get(2)
            .and_then(|p| p.parse::<usize>().ok())
            .unwrap_or(1);
        ctx.update(payload(paragraphs)).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_requested_paragraphs() {
        let one = generate(1);
        assert_eq!(one.len(), 1);
        assert!(one[0].starts_with("Lorem ipsum dolor sit amet"));
        let three = generate(3);
        assert_eq!(three.len(), 3);
        assert!(three.iter().all(|p| !p.is_empty()));
    }
}
