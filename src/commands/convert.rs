use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{MessagePayload, TEAL, error_card};
use crate::util::format_number;
use anyhow::Result;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "convert",
        about: "Convert between units of length, mass, temperature, speed, data and time",
        usage: "/convert value:<100> from:<km> to:<mi>",
        example: "/convert value:100 from:km to:mi",
        category: Category::Tools,
        options: vec![
            CommandOptionDef::text("value", "The number to convert", true),
            CommandOptionDef::text("from", "Source unit, e.g. km, kg, c, mph, mb, h", true),
            CommandOptionDef::text("to", "Target unit, e.g. mi, lb, f, kmh, gb, min", true),
        ],
        handler,
    }
}

struct Unit {
    category: &'static str,
    factor: f64,
    label: &'static str,
}

fn unit(name: &str) -> Option<Unit> {
    let key = name.trim().to_lowercase();
    let (category, factor, label) = match key.as_str() {
        // length (base: metre)
        "mm" | "millimeter" | "millimeters" => ("Length", 0.001, "mm"),
        "cm" | "centimeter" | "centimeters" => ("Length", 0.01, "cm"),
        "m" | "meter" | "meters" | "metre" | "metres" => ("Length", 1.0, "m"),
        "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => ("Length", 1000.0, "km"),
        "in" | "inch" | "inches" => ("Length", 0.0254, "in"),
        "ft" | "foot" | "feet" => ("Length", 0.3048, "ft"),
        "yd" | "yard" | "yards" => ("Length", 0.9144, "yd"),
        "mi" | "mile" | "miles" => ("Length", 1609.344, "mi"),
        "nmi" | "nauticalmile" => ("Length", 1852.0, "nmi"),
        // mass (base: kilogram)
        "mg" | "milligram" | "milligrams" => ("Mass", 1e-6, "mg"),
        "g" | "gram" | "grams" => ("Mass", 0.001, "g"),
        "kg" | "kilogram" | "kilograms" => ("Mass", 1.0, "kg"),
        "t" | "tonne" | "tonnes" | "ton" | "tons" => ("Mass", 1000.0, "t"),
        "oz" | "ounce" | "ounces" => ("Mass", 0.028_349_523_125, "oz"),
        "lb" | "lbs" | "pound" | "pounds" => ("Mass", 0.453_592_37, "lb"),
        "st" | "stone" | "stones" => ("Mass", 6.350_293_18, "st"),
        // temperature (special)
        "c" | "celsius" | "°c" => ("Temperature", 0.0, "°C"),
        "f" | "fahrenheit" | "°f" => ("Temperature", 0.0, "°F"),
        "k" | "kelvin" => ("Temperature", 0.0, "K"),
        // speed (base: m/s)
        "mps" | "m/s" => ("Speed", 1.0, "m/s"),
        "kmh" | "km/h" | "kph" => ("Speed", 1.0 / 3.6, "km/h"),
        "mph" | "mi/h" => ("Speed", 0.447_04, "mph"),
        "kn" | "knot" | "knots" => ("Speed", 0.514_444, "kn"),
        // data (base: byte)
        "b" | "byte" | "bytes" => ("Data", 1.0, "B"),
        "kb" | "kilobyte" | "kilobytes" => ("Data", 1024.0, "KB"),
        "mb" | "megabyte" | "megabytes" => ("Data", 1024.0 * 1024.0, "MB"),
        "gb" | "gigabyte" | "gigabytes" => ("Data", 1024.0 * 1024.0 * 1024.0, "GB"),
        "tb" | "terabyte" | "terabytes" => ("Data", 1024.0 * 1024.0 * 1024.0 * 1024.0, "TB"),
        // time (base: second)
        "s" | "sec" | "second" | "seconds" => ("Time", 1.0, "s"),
        "min" | "minute" | "minutes" => ("Time", 60.0, "min"),
        "h" | "hr" | "hour" | "hours" => ("Time", 3600.0, "h"),
        "d" | "day" | "days" => ("Time", 86_400.0, "d"),
        "wk" | "week" | "weeks" => ("Time", 604_800.0, "wk"),
        // volume (base: litre)
        "ml" | "milliliter" | "milliliters" | "millilitre" | "millilitres" => {
            ("Volume", 0.001, "ml")
        }
        "l" | "liter" | "liters" | "litre" | "litres" => ("Volume", 1.0, "L"),
        "gal" | "gallon" | "gallons" => ("Volume", 3.785_411_784, "gal"),
        "qt" | "quart" | "quarts" => ("Volume", 0.946_352_946, "qt"),
        "pt" | "pint" | "pints" => ("Volume", 0.473_176_473, "pt"),
        "cup" | "cups" => ("Volume", 0.236_588_236_5, "cup"),
        "floz" | "fl_oz" | "fluidounce" | "fluidounces" => ("Volume", 0.029_573_529_562_5, "fl oz"),
        // area (base: square metre)
        "m2" | "sqm" | "squaremeter" | "squaremeters" => ("Area", 1.0, "m²"),
        "cm2" | "sqcm" => ("Area", 0.0001, "cm²"),
        "km2" | "sqkm" => ("Area", 1_000_000.0, "km²"),
        "ha" | "hectare" | "hectares" => ("Area", 10_000.0, "ha"),
        "acre" | "acres" => ("Area", 4_046.856_422_4, "acre"),
        "ft2" | "sqft" => ("Area", 0.092_903_04, "ft²"),
        "mi2" | "sqmi" => ("Area", 2_589_988.110_336, "mi²"),
        // pressure (base: pascal)
        "pa" | "pascal" | "pascals" => ("Pressure", 1.0, "Pa"),
        "kpa" | "kilopascal" | "kilopascals" => ("Pressure", 1000.0, "kPa"),
        "bar" | "bars" => ("Pressure", 100_000.0, "bar"),
        "atm" | "atmosphere" | "atmospheres" => ("Pressure", 101_325.0, "atm"),
        "psi" => ("Pressure", 6_894.757_293_168, "psi"),
        // energy (base: joule)
        "j" | "joule" | "joules" => ("Energy", 1.0, "J"),
        "kj" | "kilojoule" | "kilojoules" => ("Energy", 1000.0, "kJ"),
        "cal" | "calorie" | "calories" => ("Energy", 4.184, "cal"),
        "kcal" | "kilocalorie" | "kilocalories" => ("Energy", 4184.0, "kcal"),
        "wh" | "watthour" | "watthours" => ("Energy", 3600.0, "Wh"),
        "kwh" | "kilowatthour" | "kilowatthours" => ("Energy", 3_600_000.0, "kWh"),
        _ => return None,
    };
    Some(Unit {
        category,
        factor,
        label,
    })
}

fn to_celsius(value: f64, label: &str) -> f64 {
    match label {
        "°F" => (value - 32.0) * 5.0 / 9.0,
        "K" => value - 273.15,
        _ => value,
    }
}

fn from_celsius(value: f64, label: &str) -> f64 {
    match label {
        "°F" => value * 9.0 / 5.0 + 32.0,
        "K" => value + 273.15,
        _ => value,
    }
}

fn convert(value: f64, from: &Unit, to: &Unit) -> Result<f64, String> {
    if from.category != to.category {
        return Err(format!(
            "Cannot convert {} ({}) to {} ({}).",
            from.label, from.category, to.label, to.category
        ));
    }
    if from.category == "Temperature" {
        let celsius = to_celsius(value, from.label);
        Ok(from_celsius(celsius, to.label))
    } else {
        Ok(value * from.factor / to.factor)
    }
}

const SUPPORTED_UNITS: &str = "Length: mm, cm, m, km, in, ft, yd, mi, nmi · Mass: mg, g, kg, t, oz, lb, st · Temperature: c, f, k · Speed: mps, kmh, mph, kn · Data: b, kb, mb, gb, tb · Time: s, min, h, d, wk · Volume: ml, l, gal, qt, pt, cup, floz · Area: cm2, m2, km2, ha, acre, ft2, mi2 · Pressure: pa, kpa, bar, atm, psi · Energy: j, kj, cal, kcal, wh, kwh";

fn swap_button(raw_value: &str, raw_from: &str, raw_to: &str) -> Option<Button> {
    let id = format!("convert:swap:{raw_value}:{raw_from}:{raw_to}");
    let safe = [raw_value, raw_from, raw_to].iter().all(|part| {
        !part.is_empty()
            && part.len() <= 20
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/' | ' '))
    });
    (safe && id.len() <= 90).then(|| Button::action(id, "🔄 Swap units"))
}

fn build_payload(raw_value: &str, raw_from: &str, raw_to: &str) -> MessagePayload {
    let help = Button::action("help:page:1", "ℹ️ Help");
    let value: f64 = match raw_value.replace(',', ".").parse::<f64>() {
        Ok(v) if v.is_finite() => v,
        _ => {
            return MessagePayload::new().card(
                error_card(
                    "Invalid number",
                    format!(
                        "\"{raw_value}\" is not a number. Try /convert value:100 from:km to:mi"
                    ),
                )
                .field("Supported units", SUPPORTED_UNITS),
            );
        }
    };
    let (Some(from), Some(to)) = (unit(raw_from), unit(raw_to)) else {
        return MessagePayload::new().card(
            error_card(
                "Unknown unit",
                format!("I don't know how to convert \"{raw_from}\" to \"{raw_to}\"."),
            )
            .field("Supported units", SUPPORTED_UNITS),
        );
    };
    match convert(value, &from, &to) {
        Ok(result) => {
            let mut card = Card::new("📐 Unit Converter")
                .text(format!(
                    "{} {} = {} {}",
                    format_number(value),
                    from.label,
                    format_number(result),
                    to.label
                ))
                .color(TEAL)
                .field("Value", format_number(value))
                .field("From", format!("{} ({})", from.label, from.category))
                .field("To", format!("{} ({})", to.label, to.category))
                .field("Result", format_number(result))
                .field("Category", from.category);
            if let Ok(unit_rate) = convert(1.0, &from, &to) {
                card = card.field(
                    "Rate",
                    format!(
                        "1 {} = {} {}",
                        from.label,
                        format_number(unit_rate),
                        to.label
                    ),
                );
            }
            if let Ok(inverse) = convert(1.0, &to, &from) {
                card = card.field(
                    "Inverse",
                    format!("1 {} = {} {}", to.label, format_number(inverse), from.label),
                );
            }
            card = card.footer("All In One · unit converter");
            let mut buttons = Vec::new();
            if let Some(btn) = swap_button(raw_value, raw_from, raw_to) {
                buttons.push(btn);
            }
            buttons.push(help);
            MessagePayload::new().card(card).buttons(buttons)
        }
        Err(msg) => MessagePayload::new()
            .card(error_card("Conversion failed", msg).field("Supported units", SUPPORTED_UNITS))
            .buttons(vec![help]),
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let raw_value = ctx.arg_str("value").unwrap_or_default();
        let raw_from = ctx.arg_str("from").unwrap_or_default();
        let raw_to = ctx.arg_str("to").unwrap_or_default();
        ctx.reply(build_payload(&raw_value, &raw_from, &raw_to))
            .await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    let parts: Vec<&str> = ctx.interaction.name.splitn(5, ':').collect();
    if parts.get(1).copied() == Some("swap")
        && let (Some(value), Some(from), Some(to)) = (
            parts.get(2).copied(),
            parts.get(3).copied(),
            parts.get(4).copied(),
        )
    {
        ctx.update(build_payload(value, to, from)).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{convert, unit};

    #[test]
    fn converts_length_and_mass() {
        let km = unit("km").unwrap();
        let mi = unit("mi").unwrap();
        let result = convert(100.0, &km, &mi).unwrap();
        assert!((result - 62.137_119).abs() < 0.001);
        let kg = unit("kg").unwrap();
        let lb = unit("lb").unwrap();
        assert!((convert(1.0, &kg, &lb).unwrap() - 2.204_62).abs() < 0.001);
    }

    #[test]
    fn converts_temperature() {
        let c = unit("c").unwrap();
        let f = unit("f").unwrap();
        assert!((convert(100.0, &c, &f).unwrap() - 212.0).abs() < 1e-9);
        assert!((convert(32.0, &f, &c).unwrap()).abs() < 1e-9);
        let k = unit("k").unwrap();
        assert!((convert(0.0, &c, &k).unwrap() - 273.15).abs() < 1e-9);
    }

    #[test]
    fn rejects_mismatched_categories() {
        let km = unit("km").unwrap();
        let kg = unit("kg").unwrap();
        assert!(convert(1.0, &km, &kg).is_err());
        assert!(unit("nonsense").is_none());
    }

    #[test]
    fn converts_volume_area_pressure_and_energy() {
        let l = unit("l").unwrap();
        let gal = unit("gal").unwrap();
        assert!((convert(1.0, &l, &gal).unwrap() - 0.264_172).abs() < 0.001);
        let ha = unit("ha").unwrap();
        let m2 = unit("m2").unwrap();
        assert!((convert(1.0, &ha, &m2).unwrap() - 10_000.0).abs() < 1e-6);
        let atm = unit("atm").unwrap();
        let psi = unit("psi").unwrap();
        assert!((convert(1.0, &atm, &psi).unwrap() - 14.695_9).abs() < 0.01);
        let kcal = unit("kcal").unwrap();
        let kj = unit("kj").unwrap();
        assert!((convert(1.0, &kcal, &kj).unwrap() - 4.184).abs() < 1e-6);
    }
}
