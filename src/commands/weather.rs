use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{BLUE, MessagePayload, error_card};
use anyhow::Result;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "weather",
        about: "Get the current weather and 3-day forecast for any city",
        usage: "/weather city:<Madrid>",
        example: "/weather city:Madrid",
        category: Category::Lookups,
        options: vec![CommandOptionDef::text(
            "city",
            "City name, e.g. Madrid, Tokyo, New York",
            true,
        )],
        handler,
    }
}

fn weather_desc(code: i64) -> (&'static str, &'static str) {
    match code {
        0 => ("☀️", "Clear sky"),
        1 => ("🌤️", "Mainly clear"),
        2 => ("⛅", "Partly cloudy"),
        3 => ("☁️", "Overcast"),
        45 | 48 => ("🌫️", "Fog"),
        51 | 53 | 55 => ("🌦️", "Drizzle"),
        56 | 57 => ("🌧️", "Freezing drizzle"),
        61 | 63 | 65 => ("🌧️", "Rain"),
        66 | 67 => ("🌧️", "Freezing rain"),
        71 | 73 | 75 => ("🌨️", "Snow"),
        77 => ("🌨️", "Snow grains"),
        80..=82 => ("🌦️", "Rain showers"),
        85 | 86 => ("🌨️", "Snow showers"),
        95 => ("⛈️", "Thunderstorm"),
        96 | 99 => ("⛈️", "Thunderstorm with hail"),
        _ => ("🌡️", "Unknown"),
    }
}

fn compass(deg: f64) -> &'static str {
    let dirs = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let idx = (((deg % 360.0 + 360.0) % 360.0) / 45.0).round() as usize % 8;
    dirs[idx]
}

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(|x| x.as_f64())
}

fn num_at(v: &Value, key: &str, idx: usize) -> Option<f64> {
    v.get(key)
        .and_then(|x| x.as_array())
        .and_then(|arr| arr.get(idx))
        .and_then(|x| x.as_f64())
}

fn str_at(v: &Value, key: &str, idx: usize) -> Option<String> {
    v.get(key)
        .and_then(|x| x.as_array())
        .and_then(|arr| arr.get(idx))
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
}

fn clock(iso: &str) -> String {
    iso.split('T')
        .nth(1)
        .map(|t| t.chars().take(5).collect::<String>())
        .unwrap_or_else(|| iso.to_string())
}

async fn build_payload(ctx: &Ctx, city: &str) -> MessagePayload {
    if city.is_empty() {
        return MessagePayload::new().card(error_card("Which city?", "Try /weather city:Madrid"));
    }
    let geo = ctx
        .bot
        .http
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query(&[
            ("name", city),
            ("count", "1"),
            ("language", "en"),
            ("format", "json"),
        ])
        .send()
        .await;
    let geo: Value = match geo {
        Ok(resp) => match resp.json().await {
            Ok(v) => v,
            Err(err) => {
                return MessagePayload::new().card(error_card(
                    "Weather lookup failed",
                    format!("Could not read the geocoding response: {err}"),
                ));
            }
        },
        Err(err) => {
            return MessagePayload::new().card(error_card(
                "Weather lookup failed",
                format!("Could not reach Open-Meteo: {err}"),
            ));
        }
    };
    let Some(place) = geo
        .get("results")
        .and_then(|r| r.as_array())
        .and_then(|arr| arr.first())
    else {
        return MessagePayload::new().card(error_card(
            "City not found",
            format!("I couldn't find \"{city}\". Try a bigger nearby city or check the spelling."),
        ));
    };
    let name = place.get("name").and_then(|v| v.as_str()).unwrap_or(city);
    let country = place.get("country").and_then(|v| v.as_str()).unwrap_or("");
    let admin = place.get("admin1").and_then(|v| v.as_str()).unwrap_or("");
    let lat = place
        .get("latitude")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let lon = place
        .get("longitude")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let forecast = ctx
        .bot
        .http
        .get("https://api.open-meteo.com/v1/forecast")
        .query(&[
            ("latitude", format!("{lat}")),
            ("longitude", format!("{lon}")),
            ("current", "temperature_2m,relative_humidity_2m,apparent_temperature,precipitation,weather_code,wind_speed_10m,wind_direction_10m,surface_pressure".to_string()),
            ("daily", "temperature_2m_max,temperature_2m_min,weather_code,precipitation_probability_max,sunrise,sunset".to_string()),
            ("timezone", "auto".to_string()),
            ("forecast_days", "3".to_string()),
        ])
        .send()
        .await;
    let data: Value = match forecast {
        Ok(resp) => match resp.json().await {
            Ok(v) => v,
            Err(err) => {
                return MessagePayload::new().card(error_card(
                    "Weather lookup failed",
                    format!("Could not read the forecast: {err}"),
                ));
            }
        },
        Err(err) => {
            return MessagePayload::new().card(error_card(
                "Weather lookup failed",
                format!("Could not reach Open-Meteo: {err}"),
            ));
        }
    };
    let current = data.get("current").cloned().unwrap_or(Value::Null);
    let daily = data.get("daily").cloned().unwrap_or(Value::Null);
    let code = num(&current, "weather_code").unwrap_or(-1.0) as i64;
    let (emoji, desc) = weather_desc(code);
    let temp = num(&current, "temperature_2m").unwrap_or(0.0);
    let feels = num(&current, "apparent_temperature").unwrap_or(temp);
    let humidity = num(&current, "relative_humidity_2m").unwrap_or(0.0);
    let precip = num(&current, "precipitation").unwrap_or(0.0);
    let wind = num(&current, "wind_speed_10m").unwrap_or(0.0);
    let wind_dir = num(&current, "wind_direction_10m").unwrap_or(0.0);
    let pressure = num(&current, "surface_pressure");
    let timezone = data.get("timezone").and_then(|v| v.as_str()).unwrap_or("");
    let location = if admin.is_empty() {
        format!("{name}, {country}")
    } else {
        format!("{name}, {admin}, {country}")
    };
    let to_f = |c: f64| c * 9.0 / 5.0 + 32.0;
    let mut card = Card::new(format!("{emoji} Weather · {location}"))
        .text(format!("{emoji} {desc}"))
        .color(BLUE)
        .field("Condition", desc)
        .field(
            "Temperature",
            format!("{temp:.1} °C / {:.1} °F", to_f(temp)),
        )
        .field(
            "Feels like",
            format!("{feels:.1} °C / {:.1} °F", to_f(feels)),
        )
        .field("Humidity", format!("{humidity:.0}%"))
        .field(
            "Wind",
            format!(
                "{wind:.1} km/h ({:.1} mph) {}",
                wind * 0.621_371,
                compass(wind_dir)
            ),
        )
        .field("Precipitation", format!("{precip:.1} mm"))
        .field("Coordinates", format!("{lat:.2}, {lon:.2}"));
    if let Some(pressure) = pressure.filter(|p| *p > 0.0) {
        card = card.field("Pressure", format!("{pressure:.0} hPa"));
    }
    if !timezone.is_empty() {
        card = card.field("Timezone", timezone.to_string());
    }
    if let (Some(sunrise), Some(sunset)) =
        (str_at(&daily, "sunrise", 0), str_at(&daily, "sunset", 0))
    {
        card = card.field(
            "Sunrise / Sunset",
            format!("{} / {}", clock(&sunrise), clock(&sunset)),
        );
    }
    let day_names = ["Today", "Tomorrow", "Day 3"];
    for (i, day_name) in day_names.iter().enumerate() {
        if let (Some(max), Some(min)) = (
            num_at(&daily, "temperature_2m_max", i),
            num_at(&daily, "temperature_2m_min", i),
        ) {
            let day_code = num_at(&daily, "weather_code", i).unwrap_or(-1.0) as i64;
            let (day_emoji, day_desc) = weather_desc(day_code);
            let rain = num_at(&daily, "precipitation_probability_max", i).unwrap_or(0.0);
            card = card.field(
                *day_name,
                format!(
                    "{day_emoji} {day_desc} · {max:.1}°C ({:.1}°F) / {min:.1}°C ({:.1}°F) · {rain:.0}% rain",
                    to_f(max),
                    to_f(min)
                ),
            );
        }
    }
    card = card.footer("Open-Meteo · All In One");
    let mut buttons = vec![Button::action("help:page:6", "ℹ️ Help")];
    if city.chars().count() <= 80 {
        buttons.insert(
            0,
            Button::primary(format!("weather:refresh:{city}"), "🔄 Refresh"),
        );
    }
    MessagePayload::new().card(card).buttons(buttons)
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let city = ctx.arg_str("city").unwrap_or_default();
        ctx.reply(build_payload(&ctx, &city).await).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(3, ':').collect();
    if parts.get(1).copied() == Some("refresh") {
        let city = parts.get(2).copied().unwrap_or("");
        ctx.update(build_payload(&ctx, city).await).await?;
    }
    Ok(())
}
