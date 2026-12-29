use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{MessagePayload, PURPLE};
use anyhow::Result;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

const RIDDLES: &[(&str, &str)] = &[
    ("What has keys but can't open locks?", "A piano."),
    ("What gets wetter the more it dries?", "A towel."),
    ("What has a head, a tail, but no body?", "A coin."),
    ("What has to be broken before you can use it?", "An egg."),
    (
        "I'm tall when I'm young, and short when I'm old. What am I?",
        "A candle.",
    ),
    ("What month of the year has 28 days?", "All of them."),
    ("What is full of holes but still holds water?", "A sponge."),
    ("What goes up but never comes down?", "Your age."),
    (
        "What can travel around the world while staying in a corner?",
        "A stamp.",
    ),
    ("What has many teeth but never bites?", "A comb."),
    ("What has words but never speaks?", "A book."),
    ("What has one eye but can't see?", "A needle."),
    (
        "What has a thumb and four fingers but is not alive?",
        "A glove.",
    ),
    ("What building has the most stories?", "A library."),
    (
        "What runs all around a backyard yet never moves?",
        "A fence.",
    ),
    ("What can you catch but not throw?", "A cold."),
    ("What has a neck but no head?", "A bottle."),
    (
        "What is so fragile that saying its name breaks it?",
        "Silence.",
    ),
    (
        "What goes through cities and fields but never moves?",
        "A road.",
    ),
    (
        "What has cities but no houses, forests but no trees, and water but no fish?",
        "A map.",
    ),
    ("What can fill a room but takes up no space?", "Light."),
    ("What has a bed but never sleeps?", "A river."),
    ("What has four wheels and flies?", "A garbage truck."),
    (
        "What is always in front of you but can't be seen?",
        "The future.",
    ),
    (
        "What belongs to you but other people use it more than you do?",
        "Your name.",
    ),
    ("What has a ring but no finger?", "A telephone."),
    (
        "What has an endless supply of letters but starts empty?",
        "A mailbox.",
    ),
    ("What can you break without touching it?", "A promise."),
    ("What goes up and down but doesn't move?", "A staircase."),
    ("What has a bottom at the top?", "Your legs."),
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "riddle",
        about: "Get a riddle and reveal the answer when you're ready",
        usage: "/riddle",
        example: "/riddle",
        category: Category::QuickFun,
        options: vec![],
        handler,
    }
}

fn pick(exclude: Option<usize>) -> usize {
    let mut rng = rand::rng();
    let mut idx = rng.random_range(0..RIDDLES.len());
    if let Some(ex) = exclude
        && RIDDLES.len() > 1
    {
        while idx == ex {
            idx = rng.random_range(0..RIDDLES.len());
        }
    }
    idx
}

fn hint_text(answer: &str) -> String {
    let cleaned: Vec<char> = answer.chars().filter(|c| c.is_alphanumeric()).collect();
    let first = cleaned
        .first()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    format!(
        "Starts with {} · {} letter{}",
        first,
        cleaned.len(),
        if cleaned.len() == 1 { "" } else { "s" }
    )
}

fn payload(idx: usize) -> MessagePayload {
    let idx = idx.min(RIDDLES.len() - 1);
    let (question, _) = RIDDLES[idx];
    let card = Card::new("🧩 Riddle")
        .text(question)
        .color(PURPLE)
        .field("Riddle", format!("#{} of {}", idx + 1, RIDDLES.len()))
        .footer("All In One · riddles");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("riddle:reveal:{idx}"), "👀 Reveal answer"),
        Button::action(format!("riddle:hint:{idx}"), "💡 Hint"),
        Button::action(format!("riddle:again:{idx}"), "🔁 Another riddle"),
        Button::action("help:page:3", "ℹ️ Help"),
    ])
}

fn hint_payload(idx: usize) -> MessagePayload {
    let idx = idx.min(RIDDLES.len() - 1);
    let (question, answer) = RIDDLES[idx];
    let card = Card::new("🧩 Riddle · Hint")
        .text(question)
        .color(PURPLE)
        .field("Hint", hint_text(answer))
        .field("Riddle", format!("#{} of {}", idx + 1, RIDDLES.len()))
        .footer("All In One · riddles");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("riddle:reveal:{idx}"), "👀 Reveal answer"),
        Button::action(format!("riddle:again:{idx}"), "🔁 Another riddle"),
        Button::action("help:page:3", "ℹ️ Help"),
    ])
}

fn revealed_payload(idx: usize) -> MessagePayload {
    let idx = idx.min(RIDDLES.len() - 1);
    let (question, answer) = RIDDLES[idx];
    let card = Card::new("🧩 Riddle · Answer")
        .text(question)
        .color(PURPLE)
        .field("Answer", answer)
        .field("Riddle", format!("#{} of {}", idx + 1, RIDDLES.len()))
        .footer("All In One · riddles");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("riddle:again:{idx}"), "🔁 Another riddle"),
        Button::action("help:page:3", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        ctx.reply(payload(pick(None))).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    let idx = parts
        .get(2)
        .and_then(|p| p.parse::<usize>().ok())
        .unwrap_or(0)
        .min(RIDDLES.len() - 1);
    match parts.get(1).copied().unwrap_or("") {
        "reveal" => {
            ctx.update(revealed_payload(idx)).await?;
        }
        "hint" => {
            ctx.update(hint_payload(idx)).await?;
        }
        "again" => {
            ctx.update(payload(pick(Some(idx)))).await?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::hint_text;

    #[test]
    fn builds_answer_hint() {
        assert_eq!(hint_text("A piano."), "Starts with A · 6 letters");
        assert_eq!(hint_text("A towel."), "Starts with A · 6 letters");
        assert_eq!(hint_text("A coin."), "Starts with A · 5 letters");
    }
}
