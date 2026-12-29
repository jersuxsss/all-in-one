use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, Menu};
use crate::store::{GameStats, HangmanSession};
use crate::ui::{GREEN, MessagePayload, PURPLE, RED, error_card};
use anyhow::Result;
use chrono::Utc;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

const MAX_WRONG: u32 = 6;

const WORDS: &[(&str, &str)] = &[
    ("RUST", "A systems programming language"),
    ("MATADOR", "The chat platform this bot lives on"),
    ("KEYBOARD", "You type on it"),
    ("ELEPHANT", "The largest land animal"),
    ("GIRAFFE", "The tallest animal"),
    ("PENGUIN", "A flightless bird from cold places"),
    ("DOLPHIN", "A clever marine mammal"),
    ("VOLCANO", "A mountain that can erupt"),
    ("GLACIER", "A slow-moving river of ice"),
    ("PYRAMID", "Ancient Egyptian monument"),
    ("COMPASS", "Helps you find north"),
    ("LANTERN", "A portable light"),
    ("RAINBOW", "Seven colors in the sky"),
    ("THUNDER", "The sound after lightning"),
    ("GALAXY", "A huge system of stars"),
    ("PLANET", "Earth is one"),
    ("ROCKET", "Flies into space"),
    ("SATELLITE", "Orbits a planet"),
    ("TELESCOPE", "Used to see distant stars"),
    ("OCEAN", "A vast body of salt water"),
    ("MOUNTAIN", "A very tall landform"),
    ("FOREST", "Full of trees"),
    ("DESERT", "A dry, sandy place"),
    ("ISLAND", "Land surrounded by water"),
    ("CASTLE", "A medieval fortress"),
    ("DRAGON", "A mythical fire-breathing creature"),
    ("WIZARD", "A magic user"),
    ("KNIGHT", "A medieval armored warrior"),
    ("PIRATE", "Sails the seas looking for treasure"),
    ("TREASURE", "Buried gold and jewels"),
    ("CHOCOLATE", "A sweet treat made from cocoa"),
    ("PIZZA", "An Italian dish with cheese"),
    ("BANANA", "A yellow curved fruit"),
    ("COFFEE", "A popular morning drink"),
    ("LIBRARY", "A place full of books"),
    ("GUITAR", "A six-stringed instrument"),
    ("PIANO", "An instrument with 88 keys"),
    ("VIOLIN", "A bowed string instrument"),
    ("ORCHESTRA", "A large group of musicians"),
    ("SYMPHONY", "A long piece of classical music"),
    ("BICYCLE", "Two wheels and pedals"),
    ("AIRPLANE", "A flying vehicle with wings"),
    ("SUBMARINE", "A ship that travels underwater"),
    ("HELICOPTER", "A flying machine with rotors"),
    ("BUTTERFLY", "An insect with colorful wings"),
    ("CROCODILE", "A large reptile with a big bite"),
    ("KANGAROO", "An Australian hopping animal"),
    ("SQUIRREL", "A bushy-tailed tree climber"),
    ("HEDGEHOG", "A small spiky animal"),
    ("SUNFLOWER", "A tall yellow flower"),
    ("CACTUS", "A spiky desert plant"),
    ("MUSHROOM", "A fungus that grows in damp places"),
    ("DIAMOND", "The hardest natural gemstone"),
    ("CRYSTAL", "A clear, faceted mineral"),
    ("MIRROR", "Shows your reflection"),
    ("SHADOW", "A dark shape cast by light"),
    ("WHISPER", "Speak very quietly"),
    ("HARMONY", "Notes that sound good together"),
    ("VICTORY", "Another word for winning"),
    ("JOURNEY", "A long trip"),
    ("MYSTERY", "Something hard to explain"),
    ("PUZZLE", "A brain teaser"),
    ("MACHINE", "A device that does work"),
    ("CIRCUIT", "A path for electric current"),
    ("BATTERY", "Stores electrical energy"),
    ("MAGNET", "Attracts iron"),
    ("LASER", "A focused beam of light"),
    ("ROBOT", "A programmable machine"),
    ("PIXEL", "A tiny dot on a screen"),
    ("BINARY", "Uses only 0 and 1"),
    ("CIPHER", "A secret code"),
    ("MATRIX", "A grid of numbers"),
    ("SERVER", "A computer that hosts services"),
    ("BROWSER", "Used to visit websites"),
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "hangman",
        about: "Play hangman with letter buttons and a hint",
        usage: "/hangman",
        example: "/hangman",
        category: Category::Interactive,
        options: vec![],
        handler,
    }
}

fn new_session(user_id: &str) -> HangmanSession {
    let (word, hint) = WORDS[rand::rng().random_range(0..WORDS.len())];
    HangmanSession {
        user_id: user_id.to_string(),
        word: word.to_string(),
        hint: hint.to_string(),
        guessed: String::new(),
        wrong: 0,
        finished: false,
        won: false,
        started_at: Utc::now().timestamp(),
    }
}

fn mask(word: &str, guessed: &str) -> String {
    word.chars()
        .map(|c| {
            if guessed.contains(c.to_ascii_lowercase()) {
                c.to_string()
            } else {
                "_".to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn wrong_letters(word: &str, guessed: &str) -> String {
    let mut letters: Vec<String> = guessed
        .chars()
        .filter(|c| !word.contains(c.to_ascii_uppercase()))
        .map(|c| c.to_ascii_uppercase().to_string())
        .collect();
    letters.sort();
    letters.dedup();
    if letters.is_empty() {
        "—".to_string()
    } else {
        letters.join(" ")
    }
}

fn remaining_letters(guessed: &str) -> Vec<char> {
    ('A'..='Z')
        .filter(|c| !guessed.contains(c.to_ascii_lowercase()))
        .collect()
}

fn record_text(stats: Option<&GameStats>) -> String {
    match stats {
        Some(s) => format!("{}W · {}L ({}%)", s.wins, s.losses, s.win_rate()),
        None => "No games yet".to_string(),
    }
}

fn payload(session: &HangmanSession, stats: Option<&GameStats>) -> MessagePayload {
    let lives = MAX_WRONG.saturating_sub(session.wrong);
    let (title, text, color) = if session.finished {
        if session.won {
            (
                "🎉 Hangman · You won!",
                format!("You guessed {} with {} live(s) left!", session.word, lives),
                GREEN,
            )
        } else {
            (
                "💀 Hangman · Game over",
                format!("Out of lives! The word was {}.", session.word),
                RED,
            )
        }
    } else {
        (
            "🔤 Hangman",
            format!("Guess the word: {}", mask(&session.word, &session.guessed)),
            PURPLE,
        )
    };
    let mut card = Card::new(title)
        .text(text)
        .color(color)
        .field("Hint", session.hint.clone())
        .field("Lives", format!("{lives}/{MAX_WRONG}"))
        .field(
            "Wrong letters",
            wrong_letters(&session.word, &session.guessed),
        )
        .field("Word length", session.word.chars().count().to_string())
        .field("Guesses made", session.guessed.chars().count().to_string())
        .field("Record", record_text(stats))
        .footer("All In One · hangman");
    if session.finished {
        card = card.field("Word", session.word.clone());
    }
    let buttons = vec![
        Button::primary("hangman:new", "🔄 New game"),
        Button::action("help:page:2", "ℹ️ Help"),
    ];
    if session.finished {
        return MessagePayload::new().card(card).buttons(buttons);
    }
    let remaining = remaining_letters(&session.guessed);
    let mut menu = Menu::new("hangman:guess", "Pick a letter");
    for letter in &remaining {
        menu = menu.choice(letter.to_string(), letter.to_string());
    }
    MessagePayload::new().card(card).buttons(buttons).menu(menu)
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let session = new_session(&ctx.user.id);
        ctx.bot.db.save_hangman(&session).await?;
        let stats = ctx.bot.db.get_game_stats(&ctx.user.id, "hangman").await?;
        ctx.reply(payload(&session, stats.as_ref())).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    match parts.get(1).copied().unwrap_or("") {
        "new" => {
            let session = new_session(&ctx.user.id);
            ctx.bot.db.save_hangman(&session).await?;
            let stats = ctx.bot.db.get_game_stats(&ctx.user.id, "hangman").await?;
            ctx.update(payload(&session, stats.as_ref())).await?;
        }
        "guess" => {
            let Some(raw) = ctx.values.first().cloned() else {
                return Ok(());
            };
            let Some(letter) = raw.trim().chars().next().map(|c| c.to_ascii_uppercase()) else {
                return Ok(());
            };
            if !letter.is_ascii_uppercase() {
                return Ok(());
            }
            let Some(mut session) = ctx.bot.db.get_hangman(&ctx.user.id).await? else {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "No active game",
                    "Run /hangman to start a new one.",
                )))
                .await?;
                return Ok(());
            };
            if session.finished {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "That game already ended",
                    "Run /hangman or press New game to play again.",
                )))
                .await?;
                return Ok(());
            }
            let lower = letter.to_ascii_lowercase();
            if session.guessed.contains(lower) {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "Already guessed",
                    format!("You already tried {letter}."),
                )))
                .await?;
                return Ok(());
            }
            session.guessed.push(lower);
            if !session.word.contains(letter) {
                session.wrong += 1;
            }
            let won = session
                .word
                .chars()
                .all(|c| session.guessed.contains(c.to_ascii_lowercase()));
            if won {
                session.finished = true;
                session.won = true;
                let _ = ctx
                    .bot
                    .db
                    .record_game(
                        &ctx.user.id,
                        &ctx.user.handle(),
                        "hangman",
                        "win",
                        Utc::now().timestamp(),
                    )
                    .await;
            } else if session.wrong >= MAX_WRONG {
                session.finished = true;
                session.won = false;
                let _ = ctx
                    .bot
                    .db
                    .record_game(
                        &ctx.user.id,
                        &ctx.user.handle(),
                        "hangman",
                        "loss",
                        Utc::now().timestamp(),
                    )
                    .await;
            }
            ctx.bot.db.save_hangman(&session).await?;
            let stats = ctx.bot.db.get_game_stats(&ctx.user.id, "hangman").await?;
            ctx.update(payload(&session, stats.as_ref())).await?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_and_tracks_letters() {
        assert_eq!(mask("RUST", "rs"), "R _ S _");
        assert_eq!(mask("RUST", "rsu"), "R U S _");
        assert_eq!(mask("RUST", "rsut"), "R U S T");
        assert_eq!(wrong_letters("RUST", "rsx"), "X");
        assert_eq!(wrong_letters("RUST", "rs"), "—");
        assert_eq!(remaining_letters("ab").len(), 24);
    }
}
