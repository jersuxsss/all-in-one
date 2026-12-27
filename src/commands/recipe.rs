use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{AMBER, MessagePayload, error_card};
use crate::util::truncate;
use anyhow::Result;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "recipe",
        about: "Find a recipe with ingredients and instructions",
        usage: "/recipe query:<pasta>",
        example: "/recipe query:chicken",
        category: Category::Lookups,
        options: vec![CommandOptionDef::text(
            "query",
            "Dish or ingredient to search for, e.g. pasta, chicken, cake",
            true,
        )],
        handler,
    }
}

fn field(meal: &Value, key: &str) -> String {
    meal.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string()
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let query = ctx.arg_str("query").unwrap_or_default();
        if query.is_empty() {
            ctx.reply(MessagePayload::new().card(error_card(
                "What should I cook?",
                "Try /recipe query:pasta or /recipe query:chicken",
            )))
            .await?;
            return Ok(());
        }
        let response = ctx
            .bot
            .http
            .get("https://www.themealdb.com/api/json/v1/1/search.php")
            .query(&[("s", query.clone())])
            .send()
            .await;
        let response = match response {
            Ok(r) => r,
            Err(err) => {
                ctx.reply(MessagePayload::new().card(error_card(
                    "Recipe lookup failed",
                    format!("Could not reach TheMealDB: {err}"),
                )))
                .await?;
                return Ok(());
            }
        };
        let data: Value = response.json().await.unwrap_or(Value::Null);
        let meals = data
            .get("meals")
            .and_then(|m| m.as_array())
            .cloned()
            .unwrap_or_default();
        let Some(meal) = meals.first() else {
            ctx.reply(
                MessagePayload::new().card(error_card(
                    "No recipes found",
                    format!("I couldn't find a recipe for \"{}\". Try a simpler word like pasta, chicken or cake.", truncate(&query, 60)),
                )),
            )
            .await?;
            return Ok(());
        };
        let name = field(meal, "strMeal");
        let category = field(meal, "strCategory");
        let area = field(meal, "strArea");
        let tags = field(meal, "strTags");
        let instructions = field(meal, "strInstructions")
            .replace("\r\n", " ")
            .replace('\n', " ");
        let source = field(meal, "strSource");
        let youtube = field(meal, "strYoutube");
        let id = field(meal, "idMeal");
        let mut ingredients = Vec::new();
        for i in 1..=20 {
            let ingredient = field(meal, &format!("strIngredient{i}"));
            if ingredient.is_empty() {
                continue;
            }
            let measure = field(meal, &format!("strMeasure{i}"));
            if measure.is_empty() {
                ingredients.push(ingredient);
            } else {
                ingredients.push(format!("{measure} {ingredient}"));
            }
            if ingredients.len() >= 10 {
                break;
            }
        }
        let link = if !source.is_empty() {
            source
        } else if !youtube.is_empty() {
            youtube
        } else {
            format!("https://www.themealdb.com/meal/{id}")
        };
        let mut card = Card::new(format!("🍳 Recipe · {name}"))
            .text(format!("{category} · {area}"))
            .color(AMBER)
            .field(
                "Category",
                if category.is_empty() {
                    "—".to_string()
                } else {
                    category
                },
            )
            .field(
                "Cuisine",
                if area.is_empty() {
                    "—".to_string()
                } else {
                    area
                },
            );
        if !tags.is_empty() {
            card = card.field("Tags", truncate(&tags, 120));
        }
        if !ingredients.is_empty() {
            card = card.field("Ingredients", ingredients.join("\n"));
        }
        if !instructions.is_empty() {
            card = card.field("Instructions", truncate(&instructions, 500));
        }
        card = card.footer("TheMealDB · All In One");
        ctx.reply(MessagePayload::new().card(card).buttons(vec![
            Button::link("View recipe", link),
            Button::action("help:page:6", "ℹ️ Help"),
        ]))
        .await?;
        Ok(())
    })
}
