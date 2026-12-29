use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::image::render_color;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, error_card};
use anyhow::Result;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "color",
        about: "Inspect a color: HEX, RGB, HSL, luminance, contrast and complementary",
        usage: "/color [hex:<#fc2673>]",
        example: "/color hex:#fc2673",
        category: Category::Tools,
        options: vec![CommandOptionDef::text(
            "hex",
            "Hex color like #fc2673 or rgb(252, 38, 115). Leave empty for a random color",
            false,
        )],
        handler,
    }
}

struct ColorInfo {
    hex: String,
    rgb: String,
    hsl: String,
    lum: f64,
    white: f64,
    black: f64,
    complementary: String,
    inverted: String,
}

fn parse_color(input: &str) -> Option<(u8, u8, u8)> {
    let s = input.trim().to_lowercase();
    if let Some(rest) = s.strip_prefix('#') {
        let hex = rest;
        if hex.len() == 3 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
            return Some((r, g, b));
        }
        if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some((r, g, b));
        }
        return None;
    }
    if let Some(inner) = s.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
        if parts.len() == 3 {
            let r = parts[0].parse::<u8>().ok()?;
            let g = parts[1].parse::<u8>().ok()?;
            let b = parts[2].parse::<u8>().ok()?;
            return Some((r, g, b));
        }
    }
    None
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let r = r as f64 / 255.0;
    let g = g as f64 / 255.0;
    let b = b as f64 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-9 {
        return (0.0, 0.0, l * 100.0);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h * 360.0, s * 100.0, l * 100.0)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let h = h.rem_euclid(360.0) / 360.0;
    let s = s / 100.0;
    let l = l / 100.0;
    if s == 0.0 {
        let v = (l * 255.0).round() as u8;
        return (v, v, v);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let channel = |mut t: f64| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    let r = (channel(h + 1.0 / 3.0) * 255.0).round() as u8;
    let g = (channel(h) * 255.0).round() as u8;
    let b = (channel(h - 1.0 / 3.0) * 255.0).round() as u8;
    (r, g, b)
}

fn luminance(r: u8, g: u8, b: u8) -> f64 {
    fn channel(c: u8) -> f64 {
        let v = c as f64 / 255.0;
        if v <= 0.039_28 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

fn contrast(l1: f64, l2: f64) -> f64 {
    let (a, b) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
    (a + 0.05) / (b + 0.05)
}

fn info(input: &str) -> Option<ColorInfo> {
    let (r, g, b) = parse_color(input)?;
    let hex = format!("#{r:02x}{g:02x}{b:02x}");
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let lum = luminance(r, g, b);
    let (cr, cg, cb) = hsl_to_rgb(h + 180.0, s, l);
    Some(ColorInfo {
        hex,
        rgb: format!("rgb({r}, {g}, {b})"),
        hsl: format!("hsl({h:.0}, {s:.0}%, {l:.0}%)"),
        lum,
        white: contrast(1.0, lum),
        black: contrast(lum, 0.0),
        complementary: format!("#{cr:02x}{cg:02x}{cb:02x}"),
        inverted: format!("#{:02x}{:02x}{:02x}", 255 - r, 255 - g, 255 - b),
    })
}

fn random_hex() -> String {
    let mut rng = rand::rng();
    format!(
        "#{:02x}{:02x}{:02x}",
        rng.random_range(0..=255u8),
        rng.random_range(0..=255u8),
        rng.random_range(0..=255u8)
    )
}

fn payload(info: &ColorInfo) -> MessagePayload {
    let best_contrast = info.white.max(info.black);
    let wcag = if best_contrast >= 7.0 {
        "AAA"
    } else if best_contrast >= 4.5 {
        "AA"
    } else if best_contrast >= 3.0 {
        "AA Large"
    } else {
        "Fail"
    };
    let text_color = if info.white >= info.black {
        "White"
    } else {
        "Black"
    };
    let card = Card::new(format!("🎨 Color {}", info.hex))
        .text("Here's everything about this color.")
        .color(info.hex.clone())
        .field("HEX", info.hex.to_uppercase())
        .field("RGB", &info.rgb)
        .field("HSL", &info.hsl)
        .field("Complementary", info.complementary.to_uppercase())
        .field("Inverted", info.inverted.to_uppercase())
        .field("Luminance", format!("{:.3}", info.lum))
        .field("Contrast with white", format!("{:.2}:1", info.white))
        .field("Contrast with black", format!("{:.2}:1", info.black))
        .field("Best text color", format!("{text_color} ({wcag})"))
        .footer("All In One · color tools");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary(
            format!("color:image:{}", info.hex.trim_start_matches('#')),
            "🖼️ Swatch",
        ),
        Button::action(
            format!("color:invert:{}", info.hex.trim_start_matches('#')),
            "🌗 Invert",
        ),
        Button::action("color:random", "🎲 Random color"),
        Button::action("help:page:1", "ℹ️ Help"),
    ])
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let input = ctx.arg_str("hex").unwrap_or_else(random_hex);
        let Some(info) = info(&input) else {
            ctx.reply(
                MessagePayload::new().card(
                    error_card(
                        "Invalid color",
                        format!("\"{input}\" isn't a color I recognize."),
                    )
                    .field("Examples", "#fc2673 · #f27 · rgb(252, 38, 115)"),
                ),
            )
            .await?;
            return Ok(());
        };
        ctx.reply(payload(&info)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    match parts.get(1).copied().unwrap_or("") {
        "image" => {
            let hex = parts.get(2).copied().unwrap_or("fc2673");
            let Some(info) = info(&format!("#{hex}")) else {
                return Ok(());
            };
            let png = render_color(
                &info.hex, &info.rgb, &info.hsl, info.lum, info.white, info.black,
            );
            let card = Card::new(format!("🖼️ Color Swatch {}", info.hex.to_uppercase()))
                .text("A shareable swatch with every value for this color.")
                .color(info.hex.clone())
                .footer("All In One · color tools");
            let payload = MessagePayload::new().card(card).buttons(vec![
                Button::action("color:random", "🎲 Random color"),
                Button::action("help:page:1", "ℹ️ Help"),
            ]);
            ctx.reply_with_image(payload, "color-swatch.png", png)
                .await?;
        }
        "invert" => {
            let hex = parts.get(2).copied().unwrap_or("fc2673");
            if let Some(current) = info(&format!("#{hex}")) {
                let inverted = current.inverted.clone();
                if let Some(next) = info(&inverted) {
                    ctx.update(payload(&next)).await?;
                }
            }
        }
        "random" => {
            if let Some(info) = info(&random_hex()) {
                ctx.update(payload(&info)).await?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{contrast, hsl_to_rgb, info, luminance, parse_color, rgb_to_hsl};

    #[test]
    fn parses_hex_and_rgb() {
        assert_eq!(parse_color("#fc2673"), Some((252, 38, 115)));
        assert_eq!(parse_color("#f27"), Some((255, 34, 119)));
        assert_eq!(parse_color("rgb(252, 38, 115)"), Some((252, 38, 115)));
        assert_eq!(parse_color("nope"), None);
    }

    #[test]
    fn converts_to_hsl_and_contrast() {
        let (h, s, l) = rgb_to_hsl(255, 0, 0);
        assert!((h - 0.0).abs() < 1e-6);
        assert!((s - 100.0).abs() < 1e-6);
        assert!((l - 50.0).abs() < 1e-6);
        let white = luminance(255, 255, 255);
        let black = luminance(0, 0, 0);
        assert!((contrast(white, black) - 21.0).abs() < 1e-6);
    }

    #[test]
    fn computes_complementary_and_round_trips_hsl() {
        assert_eq!(hsl_to_rgb(0.0, 100.0, 50.0), (255, 0, 0));
        assert_eq!(hsl_to_rgb(120.0, 100.0, 50.0), (0, 255, 0));
        let color = info("#ff0000").unwrap();
        assert_eq!(color.complementary, "#00ffff");
    }
}
