use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::ui::{AMBER, MessagePayload};
use anyhow::Result;
use chrono::{Datelike, Utc};
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

const FACTS: &[&str] = &[
    "Honey never spoils. Archaeologists have found 3,000-year-old honey in Egyptian tombs that was still edible.",
    "Octopuses have three hearts and blue blood.",
    "A day on Venus is longer than a year on Venus.",
    "Bananas are berries, but strawberries are not.",
    "The Eiffel Tower can grow about 15 cm taller in summer because the iron expands in the heat.",
    "Sharks existed before trees did.",
    "There are more possible chess games than atoms in the observable universe.",
    "A group of flamingos is called a flamboyance.",
    "The human nose can detect more than a trillion different scents.",
    "Wombat poop is cube-shaped.",
    "The first computer bug was an actual moth found in a Harvard Mark II computer in 1947.",
    "Light from the Sun takes about 8 minutes and 20 seconds to reach Earth.",
    "A bolt of lightning is roughly five times hotter than the surface of the Sun.",
    "Sea otters hold hands while sleeping so they don't drift apart.",
    "The Great Wall of China is not visible from space with the naked eye.",
    "A teaspoon of neutron star material would weigh about 6 billion tons.",
    "Cows have best friends and get stressed when separated.",
    "The unicorn is the national animal of Scotland.",
    "Polar bears have black skin under their transparent fur.",
    "The shortest war in history lasted about 38 minutes, between Britain and Zanzibar in 1896.",
    "Your body contains enough carbon to make about 9,000 pencils.",
    "The loudest sound ever recorded was the Krakatoa eruption in 1883, heard 4,800 km away.",
    "A snail can sleep for up to three years.",
    "The word 'robot' comes from the Czech word 'robota', meaning forced labor.",
    "There are more trees on Earth than stars in the Milky Way.",
    "A single cloud can weigh more than a million pounds.",
    "The human heart beats about 100,000 times a day.",
    "Butterflies taste with their feet.",
    "The Pacific Ocean is larger than all of Earth's land combined.",
    "An ostrich's eye is bigger than its brain.",
    "The first email was sent in 1971 by Ray Tomlinson.",
    "A day on Mercury lasts about 59 Earth days.",
    "The smell of freshly cut grass is a plant distress signal.",
    "Elephants are one of the few animals that can recognize themselves in a mirror.",
    "The average person walks about 100,000 miles in their lifetime.",
    "A hummingbird's heart can beat more than 1,200 times per minute.",
    "The coldest place on Earth, Antarctica, is technically a desert.",
    "The word 'algebra' comes from the Arabic 'al-jabr', meaning reunion of broken parts.",
    "Jupiter has a storm bigger than Earth that has been raging for centuries.",
    "A group of crows is called a murder.",
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "fact",
        about: "Learn a random fun fact with a button for another one",
        usage: "/fact",
        example: "/fact",
        category: Category::QuickFun,
        options: vec![],
        handler,
    }
}

fn payload_for(idx: usize) -> MessagePayload {
    let idx = idx.min(FACTS.len() - 1);
    let card = Card::new("💡 Did you know?")
        .text(FACTS[idx])
        .color(AMBER)
        .field("Fact", format!("#{} of {}", idx + 1, FACTS.len()))
        .field("Topic", "General knowledge")
        .footer("All In One · fun facts");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("fact:again:{idx}"), "🔁 Another fact"),
        Button::action("fact:today", "📅 Fact of the day"),
        Button::action("help:page:3", "ℹ️ Help"),
    ])
}

fn payload(exclude: Option<usize>) -> MessagePayload {
    let mut rng = rand::rng();
    let mut idx = rng.random_range(0..FACTS.len());
    if let Some(ex) = exclude
        && FACTS.len() > 1
    {
        while idx == ex {
            idx = rng.random_range(0..FACTS.len());
        }
    }
    payload_for(idx)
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
        "today" => {
            let idx = (Utc::now().ordinal() as usize) % FACTS.len();
            ctx.update(payload_for(idx)).await?;
        }
        _ => {}
    }
    Ok(())
}
