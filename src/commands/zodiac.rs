use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, PURPLE, error_card};
use anyhow::Result;
use chrono::{Datelike, NaiveDate};
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "zodiac",
        about: "Find your zodiac sign, element and traits from your birth date",
        usage: "/zodiac date:<YYYY-MM-DD>",
        example: "/zodiac date:1995-05-10",
        category: Category::Tools,
        options: vec![CommandOptionDef::text(
            "date",
            "Birth date, e.g. 1995-05-10",
            true,
        )],
        handler,
    }
}

pub struct Sign {
    pub name: &'static str,
    pub symbol: &'static str,
    pub dates: &'static str,
    pub element: &'static str,
    pub traits: &'static str,
}

pub fn zodiac(month: u32, day: u32) -> Sign {
    let (name, symbol, dates, element, traits) = match (month, day) {
        (1, 1..=19) | (12, 22..=31) => (
            "Capricorn",
            "♑",
            "Dec 22 – Jan 19",
            "Earth",
            "Disciplined, ambitious, loyal",
        ),
        (1, 20..=31) | (2, 1..=18) => (
            "Aquarius",
            "♒",
            "Jan 20 – Feb 18",
            "Air",
            "Independent, inventive, humanitarian",
        ),
        (2, 19..=29) | (3, 1..=20) => (
            "Pisces",
            "♓",
            "Feb 19 – Mar 20",
            "Water",
            "Empathetic, artistic, intuitive",
        ),
        (3, 21..=31) | (4, 1..=19) => (
            "Aries",
            "♈",
            "Mar 21 – Apr 19",
            "Fire",
            "Bold, energetic, direct",
        ),
        (4, 20..=30) | (5, 1..=20) => (
            "Taurus",
            "♉",
            "Apr 20 – May 20",
            "Earth",
            "Patient, reliable, grounded",
        ),
        (5, 21..=31) | (6, 1..=20) => (
            "Gemini",
            "♊",
            "May 21 – Jun 20",
            "Air",
            "Curious, witty, adaptable",
        ),
        (6, 21..=30) | (7, 1..=22) => (
            "Cancer",
            "♋",
            "Jun 21 – Jul 22",
            "Water",
            "Caring, protective, intuitive",
        ),
        (7, 23..=31) | (8, 1..=22) => (
            "Leo",
            "♌",
            "Jul 23 – Aug 22",
            "Fire",
            "Confident, generous, creative",
        ),
        (8, 23..=31) | (9, 1..=22) => (
            "Virgo",
            "♍",
            "Aug 23 – Sep 22",
            "Earth",
            "Analytical, practical, kind",
        ),
        (9, 23..=30) | (10, 1..=22) => (
            "Libra",
            "♎",
            "Sep 23 – Oct 22",
            "Air",
            "Fair, social, charming",
        ),
        (10, 23..=31) | (11, 1..=21) => (
            "Scorpio",
            "♏",
            "Oct 23 – Nov 21",
            "Water",
            "Passionate, determined, magnetic",
        ),
        _ => (
            "Sagittarius",
            "♐",
            "Nov 22 – Dec 21",
            "Fire",
            "Adventurous, optimistic, honest",
        ),
    };
    Sign {
        name,
        symbol,
        dates,
        element,
        traits,
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let raw = ctx.arg_str("date").unwrap_or_default();
        let parsed = NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d")
            .or_else(|_| NaiveDate::parse_from_str(raw.trim(), "%d/%m/%Y"));
        let Ok(date) = parsed else {
            ctx.reply(MessagePayload::new().card(error_card(
                "I couldn't read that date",
                "Use the format YYYY-MM-DD, like /zodiac date:1995-05-10",
            )))
            .await?;
            return Ok(());
        };
        let sign = zodiac(date.month(), date.day());
        let card = Card::new(format!("{} Zodiac Sign", sign.symbol))
            .text(format!("{} — {}", sign.name, sign.traits))
            .color(PURPLE)
            .field("Sign", format!("{} {}", sign.symbol, sign.name))
            .field("Dates", sign.dates)
            .field("Element", sign.element)
            .field("Traits", sign.traits)
            .field("Birthday", date.format("%B %-d").to_string())
            .footer("All In One · zodiac");
        ctx.reply(
            MessagePayload::new()
                .card(card)
                .buttons(vec![Button::action("help:page:1", "ℹ️ Help")]),
        )
        .await?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_boundaries() {
        assert_eq!(zodiac(1, 19).name, "Capricorn");
        assert_eq!(zodiac(1, 20).name, "Aquarius");
        assert_eq!(zodiac(2, 18).name, "Aquarius");
        assert_eq!(zodiac(2, 19).name, "Pisces");
        assert_eq!(zodiac(3, 20).name, "Pisces");
        assert_eq!(zodiac(3, 21).name, "Aries");
        assert_eq!(zodiac(5, 10).name, "Taurus");
        assert_eq!(zodiac(7, 23).name, "Leo");
        assert_eq!(zodiac(10, 23).name, "Scorpio");
        assert_eq!(zodiac(12, 21).name, "Sagittarius");
        assert_eq!(zodiac(12, 22).name, "Capricorn");
        assert_eq!(zodiac(12, 31).name, "Capricorn");
    }
}
