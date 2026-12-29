use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{BLUE, MessagePayload, error_card};
use anyhow::Result;
use chrono::{Datelike, Local, NaiveDate};
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "age",
        about: "Calculate your exact age and count down to your next birthday",
        usage: "/age date:<YYYY-MM-DD>",
        example: "/age date:1995-05-10",
        category: Category::Tools,
        options: vec![CommandOptionDef::text(
            "date",
            "Birth date, e.g. 1995-05-10",
            true,
        )],
        handler,
    }
}

pub fn parse_date(input: &str) -> Option<NaiveDate> {
    let trimmed = input.trim();
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(trimmed, "%d/%m/%Y"))
        .ok()
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    match (
        NaiveDate::from_ymd_opt(year, month, 1),
        NaiveDate::from_ymd_opt(ny, nm, 1),
    ) {
        (Some(start), Some(next)) => next.signed_duration_since(start).num_days() as u32,
        _ => 30,
    }
}

fn add_months(date: NaiveDate, months: i32) -> NaiveDate {
    let total = date.year() * 12 + date.month0() as i32 + months;
    let year = total.div_euclid(12);
    let month = total.rem_euclid(12) as u32 + 1;
    let day = date.day().min(days_in_month(year, month));
    NaiveDate::from_ymd_opt(year, month, day).unwrap_or(date)
}

fn birthday_in(year: i32, birth: NaiveDate) -> NaiveDate {
    birth
        .with_year(year)
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(year, 2, 28).unwrap_or(birth))
}

pub fn age_parts(birth: NaiveDate, today: NaiveDate) -> (i32, u32, u32) {
    let mut years = today.year() - birth.year();
    let mut anniversary = birthday_in(today.year(), birth);
    if today < anniversary {
        years -= 1;
        anniversary = birthday_in(today.year() - 1, birth);
    }
    let mut months = 0u32;
    let mut cursor = anniversary;
    loop {
        let next = add_months(cursor, 1);
        if next <= today {
            cursor = next;
            months += 1;
        } else {
            break;
        }
    }
    let days = today.signed_duration_since(cursor).num_days().max(0) as u32;
    (years, months, days)
}

pub fn next_birthday(birth: NaiveDate, today: NaiveDate) -> NaiveDate {
    let mut next = birthday_in(today.year(), birth);
    if next < today {
        next = birthday_in(today.year() + 1, birth);
    }
    next
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let raw = ctx.arg_str("date").unwrap_or_default();
        let Some(birth) = parse_date(&raw) else {
            ctx.reply(MessagePayload::new().card(error_card(
                "I couldn't read that date",
                "Use the format YYYY-MM-DD, like /age date:1995-05-10",
            )))
            .await?;
            return Ok(());
        };
        let today = Local::now().date_naive();
        if birth > today {
            ctx.reply(MessagePayload::new().card(error_card(
                "That date is in the future",
                "Give me a birth date in the past, like /age date:1995-05-10",
            )))
            .await?;
            return Ok(());
        }
        if birth.year() < 1900 {
            ctx.reply(MessagePayload::new().card(error_card(
                "That's a bit too far back",
                "Use a year between 1900 and today.",
            )))
            .await?;
            return Ok(());
        }
        let (years, months, days) = age_parts(birth, today);
        let total_days = today.signed_duration_since(birth).num_days();
        let next = next_birthday(birth, today);
        let until = next.signed_duration_since(today).num_days();
        let next_text = if until == 0 {
            format!("Today! 🎂 ({})", next.format("%A, %B %-d"))
        } else {
            format!(
                "in {} day{} · {}",
                until,
                if until == 1 { "" } else { "s" },
                next.format("%A, %B %-d")
            )
        };
        let sign = crate::commands::zodiac::zodiac(birth.month(), birth.day());
        let card = Card::new("🎂 Age Calculator")
            .text(format!(
                "You are {years} years, {months} months and {days} days old."
            ))
            .color(BLUE)
            .field("Birthday", birth.format("%B %-d, %Y").to_string())
            .field("Born on", birth.format("%A").to_string())
            .field(
                "Age",
                format!("{years} years, {months} months, {days} days"),
            )
            .field("Total months", format!("{}", years * 12 + months as i32))
            .field("Days lived", format!("{total_days}"))
            .field("Weeks lived", format!("{}", total_days / 7))
            .field("Hours lived", format!("{}", total_days * 24))
            .field("Zodiac", format!("{} {}", sign.symbol, sign.name))
            .field("Next birthday", next_text)
            .footer("All In One · age calculator");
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
    fn computes_age_parts() {
        let birth = NaiveDate::from_ymd_opt(1995, 5, 10).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 12, 27).unwrap();
        assert_eq!(age_parts(birth, today), (31, 7, 17));
        let before = NaiveDate::from_ymd_opt(2026, 5, 9).unwrap();
        assert_eq!(age_parts(birth, before), (30, 11, 29));
        let on_day = NaiveDate::from_ymd_opt(2026, 5, 10).unwrap();
        assert_eq!(age_parts(birth, on_day), (31, 0, 0));
        assert_eq!(
            next_birthday(birth, today),
            NaiveDate::from_ymd_opt(2027, 5, 10).unwrap()
        );
        assert_eq!(
            next_birthday(birth, on_day),
            NaiveDate::from_ymd_opt(2026, 5, 10).unwrap()
        );
    }

    #[test]
    fn parses_dates() {
        assert_eq!(
            parse_date("1995-05-10"),
            NaiveDate::from_ymd_opt(1995, 5, 10)
        );
        assert_eq!(
            parse_date("10/05/1995"),
            NaiveDate::from_ymd_opt(1995, 5, 10)
        );
        assert_eq!(parse_date("nope"), None);
    }
}
