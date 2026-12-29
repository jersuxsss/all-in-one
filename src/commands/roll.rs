use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, PURPLE, error_card};
use anyhow::Result;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

#[derive(Debug, Clone)]
enum Term {
    Dice {
        sign: i64,
        count: u32,
        sides: u32,
        keep: Option<(bool, u32)>,
    },
    Const {
        sign: i64,
        value: i64,
    },
}

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "roll",
        about: "Roll dice with modifiers, multiple terms and keep-highest/lowest",
        usage: "/roll dice:<2d20+3>",
        example: "/roll dice:4d6kh3",
        category: Category::Interactive,
        options: vec![CommandOptionDef::text(
            "dice",
            "Dice expression, e.g. 2d20+3, 4d6kh3, 1d20-2, 2d6+1d8+4",
            true,
        )],
        handler,
    }
}

fn parse_roll(input: &str) -> Result<Vec<Term>, String> {
    let s: String = input.chars().map(|c| c.to_ascii_lowercase()).collect();
    if s.trim().is_empty() {
        return Err("Give me something to roll, like 2d20+3.".to_string());
    }
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut terms: Vec<Term> = Vec::new();
    let mut sign: i64 = 1;
    let mut expect_term = true;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'+' {
            sign = 1;
            i += 1;
            expect_term = true;
            continue;
        }
        if bytes[i] == b'-' {
            sign = -1;
            i += 1;
            expect_term = true;
            continue;
        }
        if !expect_term {
            return Err(format!(
                "Unexpected character '{}' at position {}.",
                bytes[i] as char,
                i + 1
            ));
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        let num_str = &s[start..i];
        if i < bytes.len() && bytes[i] == b'd' {
            i += 1;
            let sides_start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if sides_start == i {
                return Err("Missing sides after 'd' (try d20).".to_string());
            }
            let sides: u32 = s[sides_start..i]
                .parse()
                .map_err(|_| "Invalid number of sides.".to_string())?;
            let count: u32 = if num_str.is_empty() {
                1
            } else {
                num_str
                    .parse()
                    .map_err(|_| "Invalid dice count.".to_string())?
            };
            if count == 0 || count > 100 {
                return Err("Dice count must be between 1 and 100.".to_string());
            }
            if !(2..=1000).contains(&sides) {
                return Err("Dice sides must be between 2 and 1000.".to_string());
            }
            let mut keep = None;
            if i + 1 < bytes.len()
                && bytes[i] == b'k'
                && (bytes[i + 1] == b'h' || bytes[i + 1] == b'l')
            {
                let high = bytes[i + 1] == b'h';
                i += 2;
                let k_start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let k: u32 = if k_start == i {
                    1
                } else {
                    s[k_start..i]
                        .parse()
                        .map_err(|_| "Invalid keep count.".to_string())?
                };
                if k == 0 || k > count {
                    return Err(format!("Keep count must be between 1 and {count}."));
                }
                keep = Some((high, k));
            }
            terms.push(Term::Dice {
                sign,
                count,
                sides,
                keep,
            });
        } else if !num_str.is_empty() {
            let value: i64 = num_str.parse().map_err(|_| "Invalid number.".to_string())?;
            terms.push(Term::Const { sign, value });
        } else {
            return Err(format!(
                "Unexpected character '{}' at position {}.",
                bytes[i] as char,
                i + 1
            ));
        }
        sign = 1;
        expect_term = false;
    }
    if terms.is_empty() {
        return Err("Give me something to roll, like 2d20+3.".to_string());
    }
    let total_dice: u32 = terms
        .iter()
        .map(|t| match t {
            Term::Dice { count, .. } => *count,
            Term::Const { .. } => 0,
        })
        .sum();
    if total_dice > 100 {
        return Err("That's more than 100 dice — let's keep it manageable.".to_string());
    }
    Ok(terms)
}

struct RolledTerm {
    label: String,
    detail: String,
}

fn roll_terms(terms: &[Term]) -> (i64, Vec<RolledTerm>, i64, i64) {
    let mut rng = rand::rng();
    let mut total = 0i64;
    let mut min = 0i64;
    let mut max = 0i64;
    let mut out = Vec::new();
    for term in terms {
        match term {
            Term::Const { sign, value } => {
                total += sign * value;
                min += sign * value;
                max += sign * value;
                out.push(RolledTerm {
                    label: format!("{}{}", if *sign < 0 { "-" } else { "+" }, value),
                    detail: format!("constant {value}"),
                });
            }
            Term::Dice {
                sign,
                count,
                sides,
                keep,
            } => {
                let rolls: Vec<u32> = (0..*count).map(|_| rng.random_range(1..=*sides)).collect();
                let (kept_sum, dropped) = if let Some((high, k)) = keep {
                    let mut sorted = rolls.clone();
                    sorted.sort();
                    if *high {
                        sorted.reverse();
                    }
                    let kept: Vec<u32> = sorted.iter().take(*k as usize).cloned().collect();
                    let dropped: Vec<u32> = sorted.iter().skip(*k as usize).cloned().collect();
                    let sum: i64 = kept.iter().map(|v| *v as i64).sum();
                    (sum, dropped)
                } else {
                    let sum: i64 = rolls.iter().map(|v| *v as i64).sum();
                    (sum, Vec::new())
                };
                total += sign * kept_sum;
                let effective = keep.map(|(_, k)| k).unwrap_or(*count) as i64;
                if *sign > 0 {
                    min += effective;
                    max += effective * *sides as i64;
                } else {
                    min -= effective * *sides as i64;
                    max -= effective;
                }
                let keep_label = match keep {
                    Some((true, k)) => format!("kh{k}"),
                    Some((false, k)) => format!("kl{k}"),
                    None => String::new(),
                };
                let label = format!(
                    "{}{}d{}{}",
                    if *sign < 0 { "-" } else { "+" },
                    count,
                    sides,
                    keep_label
                );
                let mut detail = format!(
                    "[{}] → {}",
                    rolls
                        .iter()
                        .map(|v| v.to_string())
                        .collect::<Vec<_>>()
                        .join(", "),
                    kept_sum
                );
                if !dropped.is_empty() {
                    detail.push_str(&format!(
                        " (dropped {})",
                        dropped
                            .iter()
                            .map(|v| v.to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
                out.push(RolledTerm { label, detail });
            }
        }
    }
    (total, out, min, max)
}

fn build_payload(expression: &str, username: &str) -> MessagePayload {
    let terms = match parse_roll(expression) {
        Ok(terms) => terms,
        Err(msg) => {
            let card = error_card("🎲 Dice Roll", msg).field(
                "Syntax",
                "NdS+M · examples: 2d20+3, 4d6kh3, 1d20-2, 2d6+1d8+4",
            );
            return MessagePayload::new()
                .card(card)
                .buttons(vec![Button::action("help:page:2", "ℹ️ Help")]);
        }
    };
    let dice_count: u32 = terms
        .iter()
        .map(|t| match t {
            Term::Dice { count, .. } => *count,
            Term::Const { .. } => 0,
        })
        .sum();
    let (total, rolled, min, max) = roll_terms(&terms);
    let mut card = Card::new("🎲 Dice Roll")
        .text(format!("Rolling {expression}"))
        .color(PURPLE)
        .field("Total", total.to_string())
        .field("Dice", dice_count.to_string())
        .field("Range", format!("{min} to {max}"))
        .field("Average", format!("{:.1}", (min + max) as f64 / 2.0));
    for term in &rolled {
        card = card.field(&term.label, &term.detail);
    }
    card = card.footer(format!("Rolled by @{username} · All In One"));
    let mut buttons = vec![Button::action("help:page:2", "ℹ️ Help")];
    if expression.chars().count() <= 80 {
        buttons.insert(
            0,
            Button::action(format!("roll:odds:{expression}"), "📈 Odds"),
        );
        buttons.insert(
            0,
            Button::primary(format!("roll:again:{expression}"), "🎲 Roll again"),
        );
    }
    MessagePayload::new().card(card).buttons(buttons)
}

fn odds_payload(expression: &str, username: &str) -> MessagePayload {
    let terms = match parse_roll(expression) {
        Ok(terms) => terms,
        Err(msg) => {
            let card = error_card("🎲 Dice Odds", msg).field(
                "Syntax",
                "NdS+M · examples: 2d20+3, 4d6kh3, 1d20-2, 2d6+1d8+4",
            );
            return MessagePayload::new()
                .card(card)
                .buttons(vec![Button::action("help:page:2", "ℹ️ Help")]);
        }
    };
    let samples = 1000i64;
    let mut sum = 0i64;
    let mut observed_min = i64::MAX;
    let mut observed_max = i64::MIN;
    let mut max_hits = 0i64;
    let mut min_hits = 0i64;
    let mut theoretical_min = 0i64;
    let mut theoretical_max = 0i64;
    for i in 0..samples {
        let (total, _, min, max) = roll_terms(&terms);
        if i == 0 {
            theoretical_min = min;
            theoretical_max = max;
        }
        sum += total;
        observed_min = observed_min.min(total);
        observed_max = observed_max.max(total);
        if total == max {
            max_hits += 1;
        }
        if total == min {
            min_hits += 1;
        }
    }
    let average = sum as f64 / samples as f64;
    let card = Card::new("📈 Dice Odds")
        .text(format!(
            "Estimated odds for {expression} over {samples} rolls."
        ))
        .color(PURPLE)
        .field("Expression", expression)
        .field(
            "Theoretical range",
            format!("{theoretical_min} to {theoretical_max}"),
        )
        .field("Average roll", format!("{average:.2}"))
        .field("Observed low", observed_min.to_string())
        .field("Observed high", observed_max.to_string())
        .field(
            "Chance of max",
            format!("{:.1}%", max_hits as f64 * 100.0 / samples as f64),
        )
        .field(
            "Chance of min",
            format!("{:.1}%", min_hits as f64 * 100.0 / samples as f64),
        )
        .field("Samples", samples.to_string())
        .footer(format!("Requested by @{username} · All In One"));
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(format!("roll:again:{expression}"), "🎲 Roll"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let expression = ctx.arg_str("dice").unwrap_or_default();
        ctx.reply(build_payload(&expression, &ctx.user.handle()))
            .await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(3, ':').collect();
    match parts.get(1).copied().unwrap_or("") {
        "again" => {
            let expression = parts.get(2).copied().unwrap_or("");
            ctx.update(build_payload(expression, &ctx.user.handle()))
                .await?;
        }
        "odds" => {
            let expression = parts.get(2).copied().unwrap_or("");
            ctx.update(odds_payload(expression, &ctx.user.handle()))
                .await?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Term, parse_roll, roll_terms};

    #[test]
    fn parses_basic_rolls() {
        let terms = parse_roll("2d20+3").unwrap();
        assert_eq!(terms.len(), 2);
        match &terms[0] {
            Term::Dice {
                sign,
                count,
                sides,
                keep,
            } => {
                assert_eq!(*sign, 1);
                assert_eq!(*count, 2);
                assert_eq!(*sides, 20);
                assert!(keep.is_none());
            }
            _ => panic!("expected dice"),
        }
        match &terms[1] {
            Term::Const { sign, value } => {
                assert_eq!(*sign, 1);
                assert_eq!(*value, 3);
            }
            _ => panic!("expected constant"),
        }
    }

    #[test]
    fn parses_keep_and_negative_terms() {
        let terms = parse_roll("4d6kh3 - 1d4 + 2").unwrap();
        assert_eq!(terms.len(), 3);
        match &terms[0] {
            Term::Dice { keep, .. } => assert_eq!(*keep, Some((true, 3))),
            _ => panic!("expected dice"),
        }
        match &terms[1] {
            Term::Dice { sign, sides, .. } => {
                assert_eq!(*sign, -1);
                assert_eq!(*sides, 4);
            }
            _ => panic!("expected dice"),
        }
    }

    #[test]
    fn rejects_invalid_rolls() {
        assert!(parse_roll("").is_err());
        assert!(parse_roll("d").is_err());
        assert!(parse_roll("0d6").is_err());
        assert!(parse_roll("2d1").is_err());
        assert!(parse_roll("2d6kh3").is_err());
        assert!(parse_roll("hello").is_err());
        assert!(parse_roll("2d6 3").is_err());
    }

    #[test]
    fn rolls_within_range() {
        let terms = parse_roll("2d6+3").unwrap();
        for _ in 0..50 {
            let (total, rolled, min, max) = roll_terms(&terms);
            assert!((5..=15).contains(&total), "total {total} out of range");
            assert_eq!(min, 5);
            assert_eq!(max, 15);
            assert_eq!(rolled.len(), 2);
        }
    }
}
