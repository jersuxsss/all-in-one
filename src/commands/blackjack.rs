use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card};
use crate::store::{BlackjackSession, GameStats};
use crate::ui::{AMBER, BRAND, GREEN, MessagePayload, RED, error_card};
use anyhow::Result;
use chrono::Utc;
use rand::seq::SliceRandom;
use std::future::Future;
use std::pin::Pin;

const RANKS: [&str; 13] = [
    "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
];
const SUITS: [char; 4] = ['S', 'H', 'D', 'C'];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "blackjack",
        about: "Play Blackjack against the dealer with hit and stand buttons",
        usage: "/blackjack",
        example: "/blackjack",
        category: Category::Interactive,
        options: vec![],
        handler,
    }
}

fn fresh_deck() -> Vec<String> {
    let mut deck = Vec::with_capacity(52);
    for rank in RANKS {
        for suit in SUITS {
            deck.push(format!("{rank}{suit}"));
        }
    }
    deck.shuffle(&mut rand::rng());
    deck
}

fn rank(code: &str) -> &str {
    &code[..code.len().saturating_sub(1)]
}

fn suit(code: &str) -> char {
    code.chars().last().unwrap_or('?')
}

pub fn hand_value(cards: &[String]) -> (u32, bool) {
    let mut total = 0u32;
    let mut aces = 0u32;
    for card in cards {
        match rank(card) {
            "A" => {
                total += 11;
                aces += 1;
            }
            "J" | "Q" | "K" | "10" => total += 10,
            other => total += other.parse::<u32>().unwrap_or(0),
        }
    }
    while total > 21 && aces > 0 {
        total -= 10;
        aces -= 1;
    }
    (total, aces > 0)
}

fn card_label(code: &str) -> String {
    let symbol = match suit(code) {
        'S' => "♠",
        'H' => "♥",
        'D' => "♦",
        'C' => "♣",
        _ => "?",
    };
    format!("{}{}", rank(code), symbol)
}

fn hand_text(cards: &[String]) -> String {
    cards
        .iter()
        .map(|c| card_label(c))
        .collect::<Vec<_>>()
        .join(" ")
}

fn split_cards(s: &str) -> Vec<String> {
    s.split(',')
        .filter(|c| !c.is_empty())
        .map(|c| c.to_string())
        .collect()
}

fn join_cards(cards: &[String]) -> String {
    cards.join(",")
}

fn new_session(user_id: &str) -> BlackjackSession {
    let mut deck = fresh_deck();
    let mut player = Vec::new();
    let mut dealer = Vec::new();
    for _ in 0..2 {
        if let Some(card) = deck.pop() {
            player.push(card);
        }
    }
    for _ in 0..2 {
        if let Some(card) = deck.pop() {
            dealer.push(card);
        }
    }
    BlackjackSession {
        user_id: user_id.to_string(),
        deck: join_cards(&deck),
        player: join_cards(&player),
        dealer: join_cards(&dealer),
        finished: false,
        started_at: Utc::now().timestamp(),
    }
}

fn dealer_play(session: &mut BlackjackSession) {
    let mut deck = split_cards(&session.deck);
    let mut dealer = split_cards(&session.dealer);
    while hand_value(&dealer).0 < 17 {
        match deck.pop() {
            Some(card) => dealer.push(card),
            None => break,
        }
    }
    session.deck = join_cards(&deck);
    session.dealer = join_cards(&dealer);
}

pub fn settle(session: &mut BlackjackSession) -> &'static str {
    dealer_play(session);
    let player = split_cards(&session.player);
    let dealer = split_cards(&session.dealer);
    let p = hand_value(&player).0;
    let d = hand_value(&dealer).0;
    if p > 21 {
        "loss"
    } else if d > 21 || p > d {
        "win"
    } else if p < d {
        "loss"
    } else {
        "tie"
    }
}

fn record_text(stats: Option<&GameStats>) -> String {
    match stats {
        Some(s) => format!(
            "{}W · {}L · {}P ({}%)",
            s.wins,
            s.losses,
            s.ties,
            s.win_rate()
        ),
        None => "No games yet".to_string(),
    }
}

fn payload(
    session: &BlackjackSession,
    stats: Option<&GameStats>,
    status: &str,
    color: &str,
) -> MessagePayload {
    let player = split_cards(&session.player);
    let dealer = split_cards(&session.dealer);
    let (p_total, p_soft) = hand_value(&player);
    let (d_total, d_soft) = hand_value(&dealer);
    let player_text = format!(
        "{} ({}{})",
        hand_text(&player),
        p_total,
        if p_soft { " soft" } else { "" }
    );
    let dealer_text = if session.finished {
        format!(
            "{} ({}{})",
            hand_text(&dealer),
            d_total,
            if d_soft { " soft" } else { "" }
        )
    } else {
        let first = dealer.first().map(|c| card_label(c)).unwrap_or_default();
        format!("{first} 🂠")
    };
    let card = Card::new("🃏 Blackjack")
        .text(status)
        .color(color)
        .field("Your hand", player_text)
        .field("Dealer", dealer_text)
        .field(
            "Your total",
            format!("{p_total}{}", if p_soft { " soft" } else { "" }),
        )
        .field(
            "Deck remaining",
            split_cards(&session.deck).len().to_string(),
        )
        .field(
            "Games played",
            stats.map(|s| s.played()).unwrap_or(0).to_string(),
        )
        .field(
            "Win rate",
            format!("{}%", stats.map(|s| s.win_rate()).unwrap_or(0)),
        )
        .field("Record", record_text(stats))
        .footer("All In One · blackjack");
    let buttons = if session.finished {
        vec![
            Button::primary("bj:new", "🔄 Play again"),
            Button::action("help:page:2", "ℹ️ Help"),
        ]
    } else {
        vec![
            Button::primary("bj:hit", "🃏 Hit"),
            Button::action("bj:stand", "✋ Stand"),
            Button::action("bj:new", "🔄 New game"),
            Button::action("help:page:2", "ℹ️ Help"),
        ]
    };
    MessagePayload::new().card(card).buttons(buttons)
}

fn outcome_status(outcome: &str) -> (&'static str, &'static str) {
    match outcome {
        "win" => ("🎉 You win!", GREEN),
        "loss" => ("😅 Dealer wins.", RED),
        _ => ("🤝 Push! It's a tie.", AMBER),
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let mut session = new_session(&ctx.user.id);
        let player = split_cards(&session.player);
        let mut outcome: Option<&'static str> = None;
        let (status, color) = if hand_value(&player).0 == 21 {
            session.finished = true;
            let result = settle(&mut session);
            outcome = Some(result);
            let (text, color) = outcome_status(result);
            (format!("Blackjack! {text}"), color)
        } else {
            ("Your move — hit or stand?".to_string(), BRAND)
        };
        ctx.bot.db.save_blackjack(&session).await?;
        if let Some(result) = outcome {
            let _ = ctx
                .bot
                .db
                .record_game(
                    &ctx.user.id,
                    &ctx.user.handle(),
                    "blackjack",
                    result,
                    Utc::now().timestamp(),
                )
                .await;
        }
        let stats = ctx.bot.db.get_game_stats(&ctx.user.id, "blackjack").await?;
        ctx.reply(payload(&session, stats.as_ref(), &status, color))
            .await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    let action = parts.get(1).copied().unwrap_or("");
    if action == "new" {
        let mut session = new_session(&ctx.user.id);
        let player = split_cards(&session.player);
        let mut outcome: Option<&'static str> = None;
        let (status, color) = if hand_value(&player).0 == 21 {
            session.finished = true;
            let result = settle(&mut session);
            outcome = Some(result);
            let (text, color) = outcome_status(result);
            (format!("Blackjack! {text}"), color)
        } else {
            ("Your move — hit or stand?".to_string(), BRAND)
        };
        ctx.bot.db.save_blackjack(&session).await?;
        if let Some(result) = outcome {
            let _ = ctx
                .bot
                .db
                .record_game(
                    &ctx.user.id,
                    &ctx.user.handle(),
                    "blackjack",
                    result,
                    Utc::now().timestamp(),
                )
                .await;
        }
        let stats = ctx.bot.db.get_game_stats(&ctx.user.id, "blackjack").await?;
        ctx.update(payload(&session, stats.as_ref(), &status, color))
            .await?;
        return Ok(());
    }
    let Some(mut session) = ctx.bot.db.get_blackjack(&ctx.user.id).await? else {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "No active game",
            "Run /blackjack to start a new one.",
        )))
        .await?;
        return Ok(());
    };
    if session.finished {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "That game already ended",
            "Run /blackjack or press Play again.",
        )))
        .await?;
        return Ok(());
    }
    match action {
        "hit" => {
            let mut deck = split_cards(&session.deck);
            let mut player = split_cards(&session.player);
            if let Some(card) = deck.pop() {
                player.push(card);
            }
            session.deck = join_cards(&deck);
            session.player = join_cards(&player);
            let (total, _) = hand_value(&player);
            let mut outcome: Option<&'static str> = None;
            let (status, color) = if total > 21 {
                session.finished = true;
                outcome = Some("loss");
                ("💥 Bust! You went over 21.".to_string(), RED)
            } else if total == 21 {
                session.finished = true;
                let result = settle(&mut session);
                outcome = Some(result);
                let (text, color) = outcome_status(result);
                (format!("You hit 21! {text}"), color)
            } else {
                ("You drew a card. Hit or stand?".to_string(), BRAND)
            };
            ctx.bot.db.save_blackjack(&session).await?;
            if let Some(result) = outcome {
                let _ = ctx
                    .bot
                    .db
                    .record_game(
                        &ctx.user.id,
                        &ctx.user.handle(),
                        "blackjack",
                        result,
                        Utc::now().timestamp(),
                    )
                    .await;
            }
            let stats = ctx.bot.db.get_game_stats(&ctx.user.id, "blackjack").await?;
            ctx.update(payload(&session, stats.as_ref(), &status, color))
                .await?;
        }
        "stand" => {
            session.finished = true;
            let result = settle(&mut session);
            let (text, color) = outcome_status(result);
            ctx.bot.db.save_blackjack(&session).await?;
            let _ = ctx
                .bot
                .db
                .record_game(
                    &ctx.user.id,
                    &ctx.user.handle(),
                    "blackjack",
                    result,
                    Utc::now().timestamp(),
                )
                .await;
            let stats = ctx.bot.db.get_game_stats(&ctx.user.id, "blackjack").await?;
            ctx.update(payload(&session, stats.as_ref(), text, color))
                .await?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_aces_soft_and_hard() {
        let cards = vec!["AS".to_string(), "9H".to_string()];
        assert_eq!(hand_value(&cards), (20, true));
        let cards = vec!["AS".to_string(), "9H".to_string(), "5D".to_string()];
        assert_eq!(hand_value(&cards), (15, false));
        let cards = vec!["KS".to_string(), "QH".to_string(), "2D".to_string()];
        assert_eq!(hand_value(&cards), (22, false));
        let cards = vec!["AS".to_string(), "AH".to_string()];
        assert_eq!(hand_value(&cards), (12, true));
    }

    #[test]
    fn dealer_hits_until_seventeen() {
        let mut session = BlackjackSession {
            user_id: "u".into(),
            deck: "2S,3H,10D,KD".into(),
            player: "10S,9H".into(),
            dealer: "10C,6D".into(),
            finished: false,
            started_at: 0,
        };
        dealer_play(&mut session);
        let dealer = split_cards(&session.dealer);
        assert!(hand_value(&dealer).0 >= 17);
        assert_eq!(dealer.len(), 3);
    }

    #[test]
    fn settles_outcomes() {
        let mut win = BlackjackSession {
            user_id: "u".into(),
            deck: "2S,3H".into(),
            player: "10S,9H".into(),
            dealer: "10C,7D".into(),
            finished: false,
            started_at: 0,
        };
        assert_eq!(settle(&mut win), "win");
        let mut loss = BlackjackSession {
            user_id: "u".into(),
            deck: "2S,3H".into(),
            player: "10S,8H".into(),
            dealer: "10C,9D".into(),
            finished: false,
            started_at: 0,
        };
        assert_eq!(settle(&mut loss), "loss");
        let mut push = BlackjackSession {
            user_id: "u".into(),
            deck: "2S,3H".into(),
            player: "10S,9H".into(),
            dealer: "10C,9D".into(),
            finished: false,
            started_at: 0,
        };
        assert_eq!(settle(&mut push), "tie");
    }
}
