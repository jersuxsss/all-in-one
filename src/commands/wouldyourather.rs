use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{MessagePayload, PURPLE};
use crate::util::truncate;
use anyhow::Result;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

const QUESTIONS: &[(&str, &str)] = &[
    (
        "Always have to sing instead of speak",
        "Always have to dance everywhere you go",
    ),
    ("Have unlimited money", "Have unlimited time"),
    ("Be able to fly", "Be able to turn invisible"),
    (
        "Never use social media again",
        "Never watch another movie or show",
    ),
    ("Live in a big city", "Live in a quiet village"),
    ("Only eat pizza forever", "Never eat pizza again"),
    (
        "Know every language in the world",
        "Be a master of every musical instrument",
    ),
    (
        "Have a rewind button for your life",
        "Have a pause button for your life",
    ),
    ("Always be 10 minutes late", "Always be 20 minutes early"),
    ("Have a personal chef", "Have a personal driver"),
    ("Explore space", "Explore the deepest oceans"),
    (
        "Be famous for something silly",
        "Be unknown for something great",
    ),
    ("Have no phone for a month", "Have no internet for a month"),
    (
        "Always have to tell the truth",
        "Never be able to tell anyone what you really think",
    ),
    ("Live without music", "Live without movies"),
    ("Have super strength", "Have super speed"),
    ("Get a free trip every year", "Get a free meal every day"),
    (
        "Be the smartest person in the room",
        "Be the funniest person in the room",
    ),
    ("Have a pet dragon", "Have a pet dinosaur"),
    ("Never have to sleep", "Never have to eat"),
    ("Work from anywhere", "Work four days a week in an office"),
    (
        "Have a time machine that only goes to the past",
        "Have one that only goes to the future",
    ),
    (
        "Always know what people are thinking",
        "Always know what happens next",
    ),
    (
        "Be able to talk to animals",
        "Be able to speak every human language",
    ),
    ("Have unlimited free travel", "Have unlimited free food"),
    (
        "Live in a world with magic",
        "Live in a world with advanced technology",
    ),
    ("Be a famous writer", "Be a famous scientist"),
    (
        "Have a memory that never forgets",
        "Be able to forget anything you want",
    ),
    ("Always win at board games", "Always win at video games"),
    (
        "Have a robot that cleans your home",
        "Have a robot that cooks your meals",
    ),
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "wouldyourather",
        about: "Vote on a Would You Rather question and see the results",
        usage: "/wouldyourather",
        example: "/wouldyourather",
        category: Category::Interactive,
        options: vec![],
        handler,
    }
}

fn pick(exclude: Option<usize>) -> usize {
    let mut rng = rand::rng();
    let mut idx = rng.random_range(0..QUESTIONS.len());
    if let Some(ex) = exclude
        && QUESTIONS.len() > 1
    {
        while idx == ex {
            idx = rng.random_range(0..QUESTIONS.len());
        }
    }
    idx
}

fn question_payload(idx: usize) -> MessagePayload {
    let (a, b) = QUESTIONS[idx.min(QUESTIONS.len() - 1)];
    let card = Card::new("🤔 Would You Rather…")
        .text("Pick the option you'd rather do and see how everyone else voted.")
        .color(PURPLE)
        .field("Question", format!("#{} of {}", idx + 1, QUESTIONS.len()))
        .field("Option A", a)
        .field("Option B", b)
        .footer("All In One · would you rather");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(
            format!("wyr:vote:{idx}:0"),
            format!("🅰️ {}", truncate(a, 60)),
        ),
        Button::action(
            format!("wyr:vote:{idx}:1"),
            format!("🅱️ {}", truncate(b, 60)),
        ),
        Button::action(format!("wyr:next:{idx}"), "🔄 Another question"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

fn results_payload(idx: usize, a_votes: i64, b_votes: i64, option: i64) -> MessagePayload {
    let (a, b) = QUESTIONS[idx.min(QUESTIONS.len() - 1)];
    let total = (a_votes + b_votes).max(1);
    let a_pct = (a_votes * 100) / total;
    let b_pct = 100 - a_pct;
    let leading = if a_votes > b_votes {
        "Option A"
    } else if b_votes > a_votes {
        "Option B"
    } else {
        "It's a tie"
    };
    let card = Card::new("📊 Would You Rather…")
        .text("Here's how the votes landed.")
        .color(PURPLE)
        .field("Question", format!("#{} of {}", idx + 1, QUESTIONS.len()))
        .field(
            "Option A",
            format!(
                "{a}\n{a_pct}% · {a_votes} vote{}",
                if a_votes == 1 { "" } else { "s" }
            ),
        )
        .field(
            "Option B",
            format!(
                "{b}\n{b_pct}% · {b_votes} vote{}",
                if b_votes == 1 { "" } else { "s" }
            ),
        )
        .field("Total votes", total.to_string())
        .field("Leading", leading)
        .field(
            "Your vote",
            if option == 0 { "Option A" } else { "Option B" },
        )
        .footer("All In One · would you rather");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("wyr:next:{idx}"), "🔄 Another question"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        ctx.reply(question_payload(pick(None))).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    let idx = parts
        .get(2)
        .and_then(|p| p.parse::<usize>().ok())
        .unwrap_or(0)
        .min(QUESTIONS.len() - 1);
    match parts.get(1).copied().unwrap_or("") {
        "vote" => {
            let option = parts
                .get(3)
                .and_then(|p| p.parse::<i64>().ok())
                .unwrap_or(0)
                .clamp(0, 1);
            let (a, b) = ctx.bot.db.wyr_vote(idx as i64, option).await?;
            ctx.update(results_payload(idx, a, b, option)).await?;
        }
        "next" => {
            ctx.update(question_payload(pick(Some(idx)))).await?;
        }
        _ => {}
    }
    Ok(())
}
