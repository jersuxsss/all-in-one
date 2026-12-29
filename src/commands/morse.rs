use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, TEAL, error_card};
use crate::util::truncate;
use anyhow::Result;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "morse",
        about: "Encode text to Morse code or decode Morse back to text",
        usage: "/morse text:<text> [action:<encode|decode>]",
        example: "/morse text:SOS action:encode",
        category: Category::Text,
        options: vec![
            CommandOptionDef::text("text", "Text or Morse code (use / between words)", true),
            CommandOptionDef::text(
                "action",
                "encode or decode (auto-detected if omitted)",
                false,
            )
            .with_choices(&["encode", "decode"]),
        ],
        handler,
    }
}

fn char_to_morse(c: char) -> Option<&'static str> {
    Some(match c.to_ascii_uppercase() {
        'A' => ".-",
        'B' => "-...",
        'C' => "-.-.",
        'D' => "-..",
        'E' => ".",
        'F' => "..-.",
        'G' => "--.",
        'H' => "....",
        'I' => "..",
        'J' => ".---",
        'K' => "-.-",
        'L' => ".-..",
        'M' => "--",
        'N' => "-.",
        'O' => "---",
        'P' => ".--.",
        'Q' => "--.-",
        'R' => ".-.",
        'S' => "...",
        'T' => "-",
        'U' => "..-",
        'V' => "...-",
        'W' => ".--",
        'X' => "-..-",
        'Y' => "-.--",
        'Z' => "--..",
        '0' => "-----",
        '1' => ".----",
        '2' => "..---",
        '3' => "...--",
        '4' => "....-",
        '5' => ".....",
        '6' => "-....",
        '7' => "--...",
        '8' => "---..",
        '9' => "----.",
        '.' => ".-.-.-",
        ',' => "--..--",
        '?' => "..--..",
        '!' => "-.-.--",
        '/' => "-..-.",
        '(' => "-.--.",
        ')' => "-.--.-",
        '&' => ".-...",
        ':' => "---...",
        ';' => "-.-.-.",
        '=' => "-...-",
        '+' => ".-.-.",
        '-' => "-....-",
        '_' => "..--.-",
        '"' => ".-..-.",
        '$' => "...-..-",
        '@' => ".--.-.",
        _ => return None,
    })
}

fn morse_to_char(code: &str) -> Option<char> {
    let table = [
        (".-", 'A'),
        ("-...", 'B'),
        ("-.-.", 'C'),
        ("-..", 'D'),
        (".", 'E'),
        ("..-.", 'F'),
        ("--.", 'G'),
        ("....", 'H'),
        ("..", 'I'),
        (".---", 'J'),
        ("-.-", 'K'),
        (".-..", 'L'),
        ("--", 'M'),
        ("-.", 'N'),
        ("---", 'O'),
        (".--.", 'P'),
        ("--.-", 'Q'),
        (".-.", 'R'),
        ("...", 'S'),
        ("-", 'T'),
        ("..-", 'U'),
        ("...-", 'V'),
        (".--", 'W'),
        ("-..-", 'X'),
        ("-.--", 'Y'),
        ("--..", 'Z'),
        ("-----", '0'),
        (".----", '1'),
        ("..---", '2'),
        ("...--", '3'),
        ("....-", '4'),
        (".....", '5'),
        ("-....", '6'),
        ("--...", '7'),
        ("---..", '8'),
        ("----.", '9'),
        (".-.-.-", '.'),
        ("--..--", ','),
        ("..--..", '?'),
        ("-.-.--", '!'),
        ("-..-.", '/'),
        ("-.--.", '('),
        ("-.--.-", ')'),
        (".-...", '&'),
        ("---...", ':'),
        ("-.-.-.", ';'),
        ("-...-", '='),
        (".-.-.", '+'),
        ("-....-", '-'),
        ("..--.-", '_'),
        (".-..-.", '"'),
        ("...-..-", '$'),
        (".--.-.", '@'),
    ];
    table.iter().find(|(m, _)| *m == code).map(|(_, c)| *c)
}

fn encode(text: &str) -> String {
    text.split_whitespace()
        .map(|word| {
            word.chars()
                .filter_map(char_to_morse)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" / ")
}

fn decode(text: &str) -> String {
    text.split('/')
        .map(|word| {
            word.split_whitespace()
                .map(|code| morse_to_char(code).unwrap_or('?'))
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string()
}

fn looks_morse(text: &str) -> bool {
    !text.trim().is_empty()
        && text
            .chars()
            .all(|c| matches!(c, '.' | '-' | '/' | ' ' | '\n' | '\t'))
}

fn build_payload(text: &str, action: &str) -> MessagePayload {
    let help = Button::action("help:page:5", "ℹ️ Help");
    if text.is_empty() {
        return MessagePayload::new()
            .card(
                error_card(
                    "What should I convert?",
                    "Try /morse text:SOS action:encode",
                )
                .field("Actions", "encode · decode (auto-detected when omitted)"),
            )
            .buttons(vec![help]);
    }
    let result: Result<String, String> = match action {
        "encode" => Ok(encode(text)),
        "decode" => {
            if looks_morse(text) {
                Ok(decode(text))
            } else {
                Err(
                    "Morse code can only contain dots, dashes, spaces and / between words."
                        .to_string(),
                )
            }
        }
        _ => Err("Action must be encode or decode.".to_string()),
    };
    match result {
        Ok(output) => {
            let card = Card::new("📡 Morse Code")
                .text(format!("{} → {}", action, truncate(&output, 200)))
                .color(TEAL)
                .field("Action", action)
                .field("Input", truncate(text, 300))
                .field("Output", truncate(&output, 800))
                .field("Characters", text.chars().count().to_string())
                .field("Output symbols", output.chars().count().to_string())
                .footer("All In One · morse code");
            let mut buttons = Vec::new();
            let next_action = if action == "encode" {
                "decode"
            } else {
                "encode"
            };
            let encoded = STANDARD.encode(output.as_bytes());
            if encoded.len() <= 80 {
                buttons.push(Button::action(
                    format!("morse:run:{next_action}:{encoded}"),
                    if next_action == "decode" {
                        "🔁 Decode result"
                    } else {
                        "🔁 Encode result"
                    },
                ));
            }
            buttons.push(help);
            MessagePayload::new().card(card).buttons(buttons)
        }
        Err(msg) => MessagePayload::new()
            .card(error_card("📡 Morse Code", msg))
            .buttons(vec![help]),
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let text = ctx.arg_str("text").unwrap_or_default();
        let action = ctx
            .arg_str("action")
            .map(|a| a.to_lowercase())
            .unwrap_or_else(|| {
                if looks_morse(&text) {
                    "decode".to_string()
                } else {
                    "encode".to_string()
                }
            });
        ctx.reply(build_payload(&text, &action)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(4, ':').collect();
    if parts.get(1).copied() == Some("run")
        && let (Some(action), Some(encoded)) = (parts.get(2).copied(), parts.get(3).copied())
        && let Ok(bytes) = STANDARD.decode(encoded.as_bytes())
    {
        let text = String::from_utf8_lossy(&bytes).to_string();
        ctx.update(build_payload(&text, action)).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{decode, encode, looks_morse};

    #[test]
    fn round_trips_morse() {
        assert_eq!(encode("SOS"), "... --- ...");
        assert_eq!(
            encode("HELLO WORLD"),
            ".... . .-.. .-.. --- / .-- --- .-. .-.. -.."
        );
        assert_eq!(decode("... --- ..."), "SOS");
        assert_eq!(
            decode(".... . .-.. .-.. --- / .-- --- .-. .-.. -.."),
            "HELLO WORLD"
        );
        assert!(looks_morse("... --- ..."));
        assert!(!looks_morse("SOS"));
    }
}
