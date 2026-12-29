use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{AMBER, MessagePayload};
use anyhow::Result;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

const JOKES: &[(&str, &str)] = &[
    (
        "Why do programmers prefer dark mode?",
        "Because light attracts bugs.",
    ),
    (
        "Why did the developer go broke?",
        "Because he used up all his cache.",
    ),
    (
        "How many programmers does it take to change a light bulb?",
        "None — that's a hardware problem.",
    ),
    (
        "Why do Java developers wear glasses?",
        "Because they don't C#.",
    ),
    ("What's a programmer's favorite hangout place?", "Foo Bar."),
    (
        "Why did the scarecrow win an award?",
        "Because he was outstanding in his field.",
    ),
    (
        "I told my computer I needed a break.",
        "Now it won't stop sending me KitKat ads.",
    ),
    (
        "Why don't skeletons fight each other?",
        "They don't have the guts.",
    ),
    ("What do you call fake spaghetti?", "An impasta."),
    (
        "Why did the math book look sad?",
        "Because it had too many problems.",
    ),
    ("What do you call a bear with no teeth?", "A gummy bear."),
    (
        "Why can't your nose be 12 inches long?",
        "Because then it would be a foot.",
    ),
    (
        "What did the ocean say to the beach?",
        "Nothing, it just waved.",
    ),
    (
        "Why did the bicycle fall over?",
        "Because it was two-tired.",
    ),
    ("What do you call cheese that isn't yours?", "Nacho cheese."),
    (
        "Why did the cookie go to the doctor?",
        "Because it felt crummy.",
    ),
    (
        "What did one wall say to the other wall?",
        "I'll meet you at the corner.",
    ),
    (
        "Why are elevator jokes so good?",
        "They work on many levels.",
    ),
    (
        "What do you call a fish wearing a bowtie?",
        "Sofishticated.",
    ),
    (
        "Why did the tomato turn red?",
        "Because it saw the salad dressing.",
    ),
    ("What do you call a sleeping dinosaur?", "A dino-snore."),
    (
        "Why did the golfer bring two pairs of pants?",
        "In case he got a hole in one.",
    ),
    (
        "What do you call a factory that makes okay products?",
        "A satisfactory.",
    ),
    ("Why did the coffee file a police report?", "It got mugged."),
    (
        "What do you call a belt made of watches?",
        "A waist of time.",
    ),
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "joke",
        about: "Tell a random joke with a button for another one",
        usage: "/joke",
        example: "/joke",
        category: Category::QuickFun,
        options: vec![],
        handler,
    }
}

fn payload(exclude: Option<usize>) -> MessagePayload {
    let mut rng = rand::rng();
    let mut idx = rng.random_range(0..JOKES.len());
    if let Some(ex) = exclude
        && JOKES.len() > 1
    {
        while idx == ex {
            idx = rng.random_range(0..JOKES.len());
        }
    }
    let (setup, punchline) = JOKES[idx];
    let card = Card::new("😄 Joke")
        .text(setup)
        .color(AMBER)
        .field("Setup", setup)
        .field("Punchline", punchline)
        .field("Joke", format!("#{} of {}", idx + 1, JOKES.len()))
        .footer("All In One · jokes");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("joke:again:{idx}"), "🔁 Another joke"),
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
    if parts.get(1).copied() == Some("again") {
        let exclude = parts.get(2).and_then(|p| p.parse::<usize>().ok());
        ctx.update(payload(exclude)).await?;
    }
    Ok(())
}
