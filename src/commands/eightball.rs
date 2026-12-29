use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{AMBER, GREEN, MessagePayload, RED};
use crate::util::truncate;
use anyhow::Result;
use rand::RngExt;
use rand::seq::IndexedRandom;
use std::future::Future;
use std::pin::Pin;

const POSITIVE: &[&str] = &[
    "It is certain.",
    "Without a doubt.",
    "Yes — definitely.",
    "You may rely on it.",
    "Most likely.",
    "Outlook good.",
    "Signs point to yes.",
];
const NEUTRAL: &[&str] = &[
    "Reply hazy, try again.",
    "Ask again later.",
    "Better not tell you now.",
    "Cannot predict now.",
    "Concentrate and ask again.",
];
const NEGATIVE: &[&str] = &[
    "Don't count on it.",
    "My reply is no.",
    "My sources say no.",
    "Outlook not so good.",
    "Very doubtful.",
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "8ball",
        about: "Ask the Magic 8-Ball a yes or no question",
        usage: "/8ball question:<Will it rain today?>",
        example: "/8ball question:Should I deploy on Friday?",
        category: Category::QuickFun,
        options: vec![CommandOptionDef::text(
            "question",
            "The yes or no question you want to ask",
            true,
        )],
        handler,
    }
}

fn payload(question: &str) -> MessagePayload {
    let (answer, color, mood) = {
        let mut rng = rand::rng();
        let roll = rng.random_range(0..3);
        match roll {
            0 => (
                *POSITIVE.choose(&mut rng).unwrap_or(&"Yes."),
                GREEN,
                "Positive",
            ),
            1 => (
                *NEUTRAL.choose(&mut rng).unwrap_or(&"Maybe."),
                AMBER,
                "Uncertain",
            ),
            _ => (
                *NEGATIVE.choose(&mut rng).unwrap_or(&"No."),
                RED,
                "Negative",
            ),
        }
    };
    let card = Card::new("🎱 Magic 8-Ball")
        .text(format!("You asked: {}", truncate(question, 200)))
        .color(color)
        .field("Question", truncate(question, 200))
        .field("Answer", answer)
        .field("Outlook", mood)
        .footer("All In One · magic 8-ball");
    let mut buttons = vec![Button::action("help:page:3", "ℹ️ Help")];
    if question.chars().count() <= 80 {
        buttons.insert(
            0,
            Button::primary(format!("8ball:again:{question}"), "🎱 Ask again"),
        );
    }
    MessagePayload::new().card(card).buttons(buttons)
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let question = ctx
            .arg_str("question")
            .unwrap_or_else(|| "Will today be a good day?".to_string());
        ctx.reply(payload(&question)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(3, ':').collect();
    if parts.get(1).copied() == Some("again") {
        let question = parts.get(2).copied().unwrap_or("Will today be a good day?");
        ctx.update(payload(question)).await?;
    }
    Ok(())
}
