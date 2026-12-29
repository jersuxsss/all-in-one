use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{AMBER, MessagePayload, error_card};
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "roman",
        about: "Convert numbers to Roman numerals and back",
        usage: "/roman value:<number> [action:<to-roman|from-roman>]",
        example: "/roman value:2026 action:to-roman",
        category: Category::Text,
        options: vec![
            CommandOptionDef::text("value", "A number (1-3999) or a Roman numeral", true),
            CommandOptionDef::text(
                "action",
                "to-roman or from-roman (auto-detected if omitted)",
                false,
            )
            .with_choices(&["to-roman", "from-roman"]),
        ],
        handler,
    }
}

fn to_roman(mut n: u32) -> Option<String> {
    if n == 0 || n > 3999 {
        return None;
    }
    let table = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (value, symbol) in table {
        while n >= value {
            out.push_str(symbol);
            n -= value;
        }
    }
    Some(out)
}

fn roman_value(c: char) -> Option<i64> {
    Some(match c {
        'I' => 1,
        'V' => 5,
        'X' => 10,
        'L' => 50,
        'C' => 100,
        'D' => 500,
        'M' => 1000,
        _ => return None,
    })
}

fn from_roman(input: &str) -> Option<u32> {
    let s = input.trim().to_uppercase();
    if s.is_empty() {
        return None;
    }
    let chars: Vec<char> = s.chars().collect();
    let mut total: i64 = 0;
    for i in 0..chars.len() {
        let value = roman_value(chars[i])?;
        let next = if i + 1 < chars.len() {
            roman_value(chars[i + 1])?
        } else {
            0
        };
        if value < next {
            total -= value;
        } else {
            total += value;
        }
    }
    if !(1..=3999).contains(&total) {
        return None;
    }
    let canonical = to_roman(total as u32)?;
    if canonical != s {
        return None;
    }
    Some(total as u32)
}

fn build_payload(value: &str, action: &str) -> MessagePayload {
    let help = Button::action("help:page:5", "ℹ️ Help");
    if value.is_empty() {
        return MessagePayload::new()
            .card(
                error_card(
                    "What should I convert?",
                    "Try /roman value:2026 or /roman value:MMXXVI",
                )
                .field(
                    "Actions",
                    "to-roman · from-roman (auto-detected when omitted)",
                ),
            )
            .buttons(vec![help]);
    }
    let result: Result<String, String> = match action {
        "to-roman" | "encode" => match value.trim().parse::<u32>() {
            Ok(n) => to_roman(n).ok_or_else(|| "Numbers must be between 1 and 3999.".to_string()),
            Err(_) => Err(format!("\"{value}\" is not a whole number.")),
        },
        "from-roman" | "decode" => from_roman(value)
            .map(|n| n.to_string())
            .ok_or_else(|| format!("\"{value}\" is not a valid Roman numeral (1-3999).")),
        _ => Err("Action must be to-roman or from-roman.".to_string()),
    };
    match result {
        Ok(output) => {
            let card = Card::new("🏛️ Roman Numerals")
                .text(format!("{value} → {output}"))
                .color(AMBER)
                .field("Action", action)
                .field("Input", value)
                .field("Result", &output)
                .field("Input length", value.chars().count().to_string())
                .field("Result length", output.chars().count().to_string())
                .footer("All In One · roman numerals");
            let mut buttons = Vec::new();
            let next_action = if action == "to-roman" || action == "encode" {
                "from-roman"
            } else {
                "to-roman"
            };
            if output.chars().count() <= 20 {
                buttons.push(Button::action(
                    format!("roman:run:{next_action}:{output}"),
                    "🔁 Convert back",
                ));
            }
            buttons.push(help);
            MessagePayload::new().card(card).buttons(buttons)
        }
        Err(msg) => MessagePayload::new()
            .card(error_card("🏛️ Roman Numerals", msg))
            .buttons(vec![help]),
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let value = ctx.arg_str("value").unwrap_or_default();
        let action = ctx
            .arg_str("action")
            .map(|a| a.to_lowercase())
            .unwrap_or_else(|| {
                if value.trim().chars().all(|c| c.is_ascii_digit()) {
                    "to-roman".to_string()
                } else {
                    "from-roman".to_string()
                }
            });
        ctx.reply(build_payload(&value, &action)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(4, ':').collect();
    if parts.get(1).copied() == Some("run")
        && let (Some(action), Some(value)) = (parts.get(2).copied(), parts.get(3).copied())
    {
        ctx.update(build_payload(value, action)).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{from_roman, to_roman};

    #[test]
    fn converts_both_ways() {
        assert_eq!(to_roman(2026).as_deref(), Some("MMXXVI"));
        assert_eq!(to_roman(4).as_deref(), Some("IV"));
        assert_eq!(to_roman(1994).as_deref(), Some("MCMXCIV"));
        assert_eq!(from_roman("MMXXVI"), Some(2026));
        assert_eq!(from_roman("MCMXCIV"), Some(1994));
        assert_eq!(from_roman("IIII"), None);
        assert_eq!(to_roman(0), None);
        assert_eq!(to_roman(4000), None);
    }
}
