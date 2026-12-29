use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{AMBER, MessagePayload, error_card};
use crate::util::truncate;
use anyhow::Result;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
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

fn error_payload(title: &str, text: String) -> MessagePayload {
    MessagePayload::new()
        .card(error_card(title, text))
        .buttons(vec![Button::action("help:page:6", "ℹ️ Help")])
}

async fn build_payload(ctx: &Ctx, query: Option<&str>) -> MessagePayload {
    let query = query.map(|q| q.trim().to_string()).unwrap_or_default();
    let url = if query.is_empty() {
        "https://www.themealdb.com/api/json/v1/1/random.php".to_string()
    } else {
        "https://www.themealdb.com/api/json/v1/1/search.php".to_string()
    };
    let mut request = ctx.bot.http.get(&url);
    if !query.is_empty() {
        request = request.query(&[("s", query.clone())]);
    }
    let response = match request.send().await {
        Ok(r) => r,
        Err(err) => {
            return error_payload(
                "Recipe lookup failed",
                format!("Could not reach TheMealDB: {err}"),
            );
        }
    };
    let data: Value = response.json().await.unwrap_or(Value::Null);
    let meals = data
        .get("meals")
        .and_then(|m| m.as_array())
        .cloned()
        .unwrap_or_default();
    let Some(meal) = meals.first() else {
        return error_payload(
            "No recipes found",
            format!(
                "I couldn't find a recipe for \"{}\". Try a simpler word like pasta, chicken or cake.",
                truncate(&query, 60)
            ),
        );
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
        if ingredients.len() >= 12 {
            break;
        }
    }
    let link = if !source.is_empty() {
        source
    } else if !youtube.is_empty() {
        youtube.clone()
    } else {
        format!("https://www.themealdb.com/meal/{id}")
    };
    let mut card = Card::new(format!("🍳 Recipe · {name}"))
        .text(format!("{category} · {area}"))
        .color(AMBER)
        .field("Recipe", name.clone())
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
        )
        .field(
            "Recipe ID",
            if id.is_empty() { "—".to_string() } else { id },
        );
    if !tags.is_empty() {
        card = card.field("Tags", truncate(&tags, 120));
    }
    card = card.field("Ingredients count", ingredients.len().to_string());
    if !ingredients.is_empty() {
        card = card.field("Ingredients", ingredients.join("\n"));
    }
    if !instructions.is_empty() {
        card = card.field("Instructions", truncate(&instructions, 500));
    }
    card = card.footer("TheMealDB · All In One");
    let mut buttons = vec![
        Button::link("View recipe", link),
        Button::action("recipe:random", "🎲 Random recipe"),
        Button::action("help:page:6", "ℹ️ Help"),
    ];
    if !youtube.is_empty() {
        buttons.insert(1, Button::link("▶️ Watch video", youtube));
    }
    if !query.is_empty() {
        let encoded = STANDARD.encode(query.as_bytes());
        buttons.insert(
            buttons.len().saturating_sub(1),
            Button::action(format!("recipe:refresh:{encoded}"), "🔄 Refresh"),
        );
    }
    MessagePayload::new().card(card).buttons(buttons)
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let query = ctx.arg_str("query").unwrap_or_default();
        if query.trim().is_empty() {
            ctx.reply(error_payload(
                "What should I cook?",
                "Try /recipe query:pasta or /recipe query:chicken".to_string(),
            ))
            .await?;
            return Ok(());
        }
        ctx.reply(build_payload(&ctx, Some(&query)).await).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(3, ':').collect();
    match parts.get(1).copied().unwrap_or("") {
        "random" => {
            ctx.update(build_payload(&ctx, None).await).await?;
        }
        "refresh" => {
            if let Some(encoded) = parts.get(2).copied()
                && let Ok(bytes) = STANDARD.decode(encoded.as_bytes())
            {
                let query = String::from_utf8_lossy(&bytes).to_string();
                ctx.update(build_payload(&ctx, Some(&query)).await).await?;
            }
        }
        _ => {}
    }
    Ok(())
}
