use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{GREEN, MessagePayload, error_card};
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "bmi",
        about: "Calculate your body mass index and healthy weight range",
        usage: "/bmi weight:<kg> height:<cm>",
        example: "/bmi weight:70 height:175",
        category: Category::Tools,
        options: vec![
            CommandOptionDef::number("weight", "Weight in kilograms", true),
            CommandOptionDef::number("height", "Height in centimeters", true),
        ],
        handler,
    }
}

pub fn bmi(weight_kg: f64, height_cm: f64) -> f64 {
    let m = height_cm / 100.0;
    weight_kg / (m * m)
}

pub fn category(bmi: f64) -> &'static str {
    if bmi < 18.5 {
        "Underweight"
    } else if bmi < 25.0 {
        "Normal weight"
    } else if bmi < 30.0 {
        "Overweight"
    } else {
        "Obesity"
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let weight = ctx.arg_f64("weight");
        let height = ctx.arg_f64("height");
        let (Some(weight), Some(height)) = (weight, height) else {
            ctx.reply(MessagePayload::new().card(error_card(
                "I need your weight and height",
                "Try /bmi weight:70 height:175",
            )))
            .await?;
            return Ok(());
        };
        if !(20.0..=500.0).contains(&weight) || !(50.0..=300.0).contains(&height) {
            ctx.reply(MessagePayload::new().card(error_card(
                "Those numbers look off",
                "Use weight in kg (20-500) and height in cm (50-300).",
            )))
            .await?;
            return Ok(());
        }
        let value = bmi(weight, height);
        let m = height / 100.0;
        let low = 18.5 * m * m;
        let high = 24.9 * m * m;
        let card = Card::new("⚖️ BMI Calculator")
            .text(format!("Your BMI is {value:.1} — {}", category(value)))
            .color(GREEN)
            .field("Weight", format!("{weight:.1} kg"))
            .field("Height", format!("{height:.0} cm"))
            .field("BMI", format!("{value:.1}"))
            .field("Category", category(value))
            .field("Healthy range", format!("{low:.1} – {high:.1} kg"))
            .footer("All In One · health tools");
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
    fn computes_bmi_and_categories() {
        assert!((bmi(70.0, 175.0) - 22.857).abs() < 0.01);
        assert_eq!(category(17.0), "Underweight");
        assert_eq!(category(22.0), "Normal weight");
        assert_eq!(category(27.0), "Overweight");
        assert_eq!(category(32.0), "Obesity");
    }
}
