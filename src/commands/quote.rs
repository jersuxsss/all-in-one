use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{BLUE, MessagePayload};
use anyhow::Result;
use chrono::{Datelike, Utc};
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

const QUOTES: &[(&str, &str)] = &[
    (
        "The only way to do great work is to love what you do.",
        "Steve Jobs",
    ),
    (
        "Whether you think you can or you think you can't, you're right.",
        "Henry Ford",
    ),
    (
        "The best way to predict the future is to invent it.",
        "Alan Kay",
    ),
    (
        "Simplicity is the ultimate sophistication.",
        "Leonardo da Vinci",
    ),
    (
        "It always seems impossible until it's done.",
        "Nelson Mandela",
    ),
    (
        "The journey of a thousand miles begins with a single step.",
        "Lao Tzu",
    ),
    ("Stay hungry, stay foolish.", "Steve Jobs"),
    ("Talk is cheap. Show me the code.", "Linus Torvalds"),
    (
        "Programs must be written for people to read, and only incidentally for machines to execute.",
        "Harold Abelson",
    ),
    (
        "Premature optimization is the root of all evil.",
        "Donald Knuth",
    ),
    (
        "The best time to plant a tree was 20 years ago. The second best time is now.",
        "Chinese Proverb",
    ),
    (
        "Success is not final, failure is not fatal: it is the courage to continue that counts.",
        "Winston Churchill",
    ),
    (
        "In the middle of difficulty lies opportunity.",
        "Albert Einstein",
    ),
    (
        "Life is what happens when you're busy making other plans.",
        "John Lennon",
    ),
    (
        "The only limit to our realization of tomorrow is our doubts of today.",
        "Franklin D. Roosevelt",
    ),
    (
        "Do what you can, with what you have, where you are.",
        "Theodore Roosevelt",
    ),
    ("Creativity is intelligence having fun.", "Albert Einstein"),
    (
        "The future belongs to those who believe in the beauty of their dreams.",
        "Eleanor Roosevelt",
    ),
    (
        "Don't watch the clock; do what it does. Keep going.",
        "Sam Levenson",
    ),
    (
        "Everything you've ever wanted is on the other side of fear.",
        "George Addair",
    ),
    (
        "The secret of getting ahead is getting started.",
        "Mark Twain",
    ),
    ("Well done is better than well said.", "Benjamin Franklin"),
    (
        "An investment in knowledge pays the best interest.",
        "Benjamin Franklin",
    ),
    (
        "The mind is everything. What you think you become.",
        "Buddha",
    ),
    ("What we think, we become.", "Buddha"),
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "quote",
        about: "Share a random inspirational quote",
        usage: "/quote",
        example: "/quote",
        category: Category::QuickFun,
        options: vec![],
        handler,
    }
}

fn payload_for(idx: usize) -> MessagePayload {
    let idx = idx.min(QUOTES.len() - 1);
    let (quote, author) = QUOTES[idx];
    let card = Card::new("💬 Quote")
        .text(format!("\"{quote}\""))
        .color(BLUE)
        .field("Quote", format!("\"{quote}\""))
        .field("Author", author)
        .field("Number", format!("#{} of {}", idx + 1, QUOTES.len()))
        .footer("All In One · quotes");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("quote:again:{idx}"), "🔁 Another quote"),
        Button::action(format!("quote:image:{idx}"), "🖼️ Make image"),
        Button::action("quote:today", "📅 Quote of the day"),
        Button::action("help:page:3", "ℹ️ Help"),
    ])
}

fn payload(exclude: Option<usize>) -> MessagePayload {
    let mut rng = rand::rng();
    let mut idx = rng.random_range(0..QUOTES.len());
    if let Some(ex) = exclude
        && QUOTES.len() > 1
    {
        while idx == ex {
            idx = rng.random_range(0..QUOTES.len());
        }
    }
    payload_for(idx)
}

fn image_payload(idx: usize) -> MessagePayload {
    let (quote, author) = QUOTES[idx.min(QUOTES.len() - 1)];
    let card = Card::new("🖼️ Quote Card")
        .text(format!("\"{quote}\" — {author}"))
        .color(BLUE)
        .footer("All In One · quote cards");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("quote:again:{idx}"), "🔁 Another quote"),
        Button::action("help:page:3", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        ctx.reply(payload(None)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    match parts.get(1).copied().unwrap_or("") {
        "again" => {
            let exclude = parts.get(2).and_then(|p| p.parse::<usize>().ok());
            ctx.update(payload(exclude)).await?;
        }
        "image" => {
            let idx = parts
                .get(2)
                .and_then(|p| p.parse::<usize>().ok())
                .unwrap_or(0)
                .min(QUOTES.len() - 1);
            let (quote, author) = QUOTES[idx];
            let png = crate::image::render_quote(quote, author);
            ctx.reply_with_image(image_payload(idx), "quote.png", png)
                .await?;
        }
        "today" => {
            let idx = (Utc::now().ordinal() as usize) % QUOTES.len();
            ctx.update(payload_for(idx)).await?;
        }
        _ => {}
    }
    Ok(())
}
