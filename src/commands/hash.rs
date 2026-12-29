use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, TEAL, error_card};
use crate::util::truncate;
use anyhow::Result;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "hash",
        about: "Hash text with SHA-256, SHA-512, SHA-1 or MD5",
        usage: "/hash algorithm:<sha256|sha512|sha1|md5> text:<text>",
        example: "/hash algorithm:sha256 text:hello",
        category: Category::Tools,
        options: vec![
            CommandOptionDef::text("algorithm", "sha256, sha512, sha1 or md5", true)
                .with_choices(&["sha256", "sha512", "sha1", "md5"]),
            CommandOptionDef::text("text", "The text to hash", true),
        ],
        handler,
    }
}

fn hash_text(algorithm: &str, text: &str) -> Result<(String, usize), String> {
    let bytes = text.as_bytes();
    match algorithm {
        "sha256" | "sha-256" => Ok((hex::encode(Sha256::digest(bytes)), 256)),
        "sha512" | "sha-512" => Ok((hex::encode(Sha512::digest(bytes)), 512)),
        "sha1" | "sha-1" => Ok((hex::encode(Sha1::digest(bytes)), 160)),
        "md5" => Ok((hex::encode(Md5::digest(bytes)), 128)),
        _ => Err("Algorithm must be sha256, sha512, sha1 or md5.".to_string()),
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let algorithm = ctx
            .arg_str("algorithm")
            .unwrap_or_else(|| "sha256".to_string())
            .to_lowercase();
        let text = ctx.arg_str("text").unwrap_or_default();
        match hash_text(&algorithm, &text) {
            Ok((digest, bits)) => {
                let mut card = Card::new("🔐 Hash")
                    .text(format!("{} hash of your text.", algorithm.to_uppercase()))
                    .color(TEAL)
                    .field("Algorithm", algorithm.to_uppercase())
                    .field("Input", truncate(&text, 300))
                    .field("Hash", &digest)
                    .field("Hash (uppercase)", digest.to_uppercase())
                    .field("Length", format!("{bits} bits"))
                    .field("Input size", format!("{} bytes", text.len()));
                if let Ok(bytes) = hex::decode(&digest) {
                    card = card.field("Base64", STANDARD.encode(bytes));
                }
                card = card.footer("All In One · hashing");
                ctx.reply(
                    MessagePayload::new()
                        .card(card)
                        .buttons(vec![Button::action("help:page:1", "ℹ️ Help")]),
                )
                .await?;
            }
            Err(msg) => {
                ctx.reply(MessagePayload::new().card(error_card("🔐 Hash", msg)))
                    .await?;
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::hash_text;

    #[test]
    fn known_hashes() {
        let (digest, bits) = hash_text("sha256", "hello").unwrap();
        assert_eq!(
            digest,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
        assert_eq!(bits, 256);
        let (digest, _) = hash_text("md5", "hello").unwrap();
        assert_eq!(digest, "5d41402abc4b2a76b9719d911017c592");
        assert!(hash_text("nope", "hello").is_err());
    }
}
