use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::ui::{BLUE, MessagePayload, error_card};
use crate::util::format_number;
use anyhow::Result;
use rand::RngExt;
use std::future::Future;
use std::pin::Pin;

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "calc",
        about: "Evaluate a math expression with functions and constants",
        usage: "/calc expression:<2+2*2>",
        example: "/calc expression:sqrt(144) + 2^3",
        category: Category::Tools,
        options: vec![CommandOptionDef::text(
            "expression",
            "Math expression: + - * / % ^, parentheses, sqrt(), sin(), log(), pi, e…",
            true,
        )],
        handler,
    }
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    fn new(input: &str) -> Self {
        Self {
            chars: input.chars().collect(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += 1;
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.pos += 1;
        }
    }

    fn parse(mut self) -> Result<f64, String> {
        let value = self.parse_expr()?;
        self.skip_ws();
        if let Some(ch) = self.peek() {
            return Err(format!("Unexpected character '{ch}'."));
        }
        if !value.is_finite() {
            return Err("The result is not a finite number.".to_string());
        }
        Ok(value)
    }

    fn parse_expr(&mut self) -> Result<f64, String> {
        let mut value = self.parse_term()?;
        loop {
            self.skip_ws();
            match self.peek() {
                Some('+') => {
                    self.bump();
                    value += self.parse_term()?;
                }
                Some('-') => {
                    self.bump();
                    value -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Ok(value)
    }

    fn parse_term(&mut self) -> Result<f64, String> {
        let mut value = self.parse_unary()?;
        loop {
            self.skip_ws();
            match self.peek() {
                Some('*') => {
                    self.bump();
                    value *= self.parse_unary()?;
                }
                Some('/') => {
                    self.bump();
                    let rhs = self.parse_unary()?;
                    if rhs == 0.0 {
                        return Err("Division by zero.".to_string());
                    }
                    value /= rhs;
                }
                Some('%') => {
                    self.bump();
                    let rhs = self.parse_unary()?;
                    if rhs == 0.0 {
                        return Err("Modulo by zero.".to_string());
                    }
                    value %= rhs;
                }
                _ => break,
            }
        }
        Ok(value)
    }

    fn parse_unary(&mut self) -> Result<f64, String> {
        self.skip_ws();
        match self.peek() {
            Some('-') => {
                self.bump();
                Ok(-self.parse_unary()?)
            }
            Some('+') => {
                self.bump();
                self.parse_unary()
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<f64, String> {
        let base = self.parse_primary()?;
        self.skip_ws();
        if self.peek() == Some('^') {
            self.bump();
            let exponent = self.parse_unary()?;
            Ok(base.powf(exponent))
        } else {
            Ok(base)
        }
    }

    fn parse_primary(&mut self) -> Result<f64, String> {
        self.skip_ws();
        match self.peek() {
            Some('(') => {
                self.bump();
                let value = self.parse_expr()?;
                self.skip_ws();
                if self.bump() != Some(')') {
                    return Err("Missing closing parenthesis.".to_string());
                }
                Ok(value)
            }
            Some(c) if c.is_ascii_digit() || c == '.' => self.parse_number(),
            Some(c) if c.is_ascii_alphabetic() => self.parse_ident(),
            Some(c) => Err(format!("Unexpected character '{c}'.")),
            None => Err("The expression ends unexpectedly.".to_string()),
        }
    }

    fn parse_number(&mut self) -> Result<f64, String> {
        let start = self.pos;
        let mut seen_dot = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.pos += 1;
            } else if c == '.' && !seen_dot {
                seen_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            let next = self.peek_at(1);
            let valid_exp = match next {
                Some(c) if c.is_ascii_digit() => true,
                Some('+') | Some('-') => matches!(self.peek_at(2), Some(c) if c.is_ascii_digit()),
                _ => false,
            };
            if valid_exp {
                self.pos += 1;
                if matches!(self.peek(), Some('+') | Some('-')) {
                    self.pos += 1;
                }
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.pos += 1;
                }
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        text.parse::<f64>()
            .map_err(|_| format!("Invalid number '{text}'."))
    }

    fn parse_ident(&mut self) -> Result<f64, String> {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let name: String = self.chars[start..self.pos]
            .iter()
            .collect::<String>()
            .to_lowercase();
        self.skip_ws();
        if self.peek() == Some('(') {
            self.bump();
            let mut args = Vec::new();
            self.skip_ws();
            if self.peek() == Some(')') {
                self.bump();
            } else {
                loop {
                    args.push(self.parse_expr()?);
                    self.skip_ws();
                    match self.bump() {
                        Some(',') => continue,
                        Some(')') => break,
                        _ => return Err(format!("Missing ')' after {name}().")),
                    }
                }
            }
            call_function(&name, &args)
        } else {
            match name.as_str() {
                "pi" => Ok(std::f64::consts::PI),
                "e" => Ok(std::f64::consts::E),
                "tau" => Ok(std::f64::consts::TAU),
                "phi" => Ok(std::f64::consts::GOLDEN_RATIO),
                _ => Err(format!("Unknown name '{name}'.")),
            }
        }
    }
}

fn call_function(name: &str, args: &[f64]) -> Result<f64, String> {
    let one = |f: fn(f64) -> f64| -> Result<f64, String> {
        if args.len() != 1 {
            return Err(format!("{name}() takes exactly one argument."));
        }
        Ok(f(args[0]))
    };
    let two = |f: fn(f64, f64) -> f64| -> Result<f64, String> {
        if args.len() != 2 {
            return Err(format!("{name}() takes exactly two arguments."));
        }
        Ok(f(args[0], args[1]))
    };
    match name {
        "sqrt" => {
            let v = one(f64::sqrt)?;
            if v.is_nan() {
                Err("sqrt() needs a non-negative number.".to_string())
            } else {
                Ok(v)
            }
        }
        "cbrt" => one(f64::cbrt),
        "abs" => one(f64::abs),
        "sin" => one(f64::sin),
        "cos" => one(f64::cos),
        "tan" => one(f64::tan),
        "asin" => one(f64::asin),
        "acos" => one(f64::acos),
        "atan" => one(f64::atan),
        "sinh" => one(f64::sinh),
        "cosh" => one(f64::cosh),
        "tanh" => one(f64::tanh),
        "ln" => {
            let v = one(f64::ln)?;
            if v.is_nan() {
                Err("ln() needs a positive number.".to_string())
            } else {
                Ok(v)
            }
        }
        "log" => {
            let v = one(f64::log10)?;
            if v.is_nan() {
                Err("log() needs a positive number.".to_string())
            } else {
                Ok(v)
            }
        }
        "log2" => {
            let v = one(f64::log2)?;
            if v.is_nan() {
                Err("log2() needs a positive number.".to_string())
            } else {
                Ok(v)
            }
        }
        "log10" => {
            let v = one(f64::log10)?;
            if v.is_nan() {
                Err("log10() needs a positive number.".to_string())
            } else {
                Ok(v)
            }
        }
        "fact" => {
            if args.len() != 1 {
                return Err("fact() takes exactly one argument.".to_string());
            }
            let n = args[0];
            if n < 0.0 || n > 170.0 || n.fract() != 0.0 {
                return Err("fact() needs a whole number between 0 and 170.".to_string());
            }
            let mut result = 1.0f64;
            for i in 2..=(n as u32) {
                result *= i as f64;
            }
            Ok(result)
        }
        "exp" => one(f64::exp),
        "floor" => one(f64::floor),
        "ceil" => one(f64::ceil),
        "round" => one(f64::round),
        "trunc" => one(f64::trunc),
        "sign" => one(f64::signum),
        "deg" => one(f64::to_degrees),
        "rad" => one(f64::to_radians),
        "min" => two(f64::min),
        "max" => two(f64::max),
        "pow" => two(f64::powf),
        "hypot" => two(f64::hypot),
        "atan2" => two(f64::atan2),
        "log1p" => one(f64::ln_1p),
        "expm1" => one(f64::exp_m1),
        "gcd" | "lcm" => {
            if args.len() != 2 {
                return Err(format!("{name}() takes exactly two arguments."));
            }
            if args
                .iter()
                .any(|v| *v < 0.0 || v.fract() != 0.0 || *v > 1e15)
            {
                return Err(format!("{name}() needs two non-negative whole numbers."));
            }
            let a = args[0] as u64;
            let b = args[1] as u64;
            let mut x = a;
            let mut y = b;
            while y != 0 {
                let t = y;
                y = x % y;
                x = t;
            }
            if name == "gcd" {
                Ok(x as f64)
            } else {
                let lcm = a.checked_div(x).and_then(|q| q.checked_mul(b)).unwrap_or(0);
                Ok(lcm as f64)
            }
        }
        _ => Err(format!("Unknown function '{name}'.")),
    }
}

const EXAMPLES: &[&str] = &[
    "2+2*2",
    "sqrt(144) + 2^3",
    "sin(pi/2)",
    "log10(1000)",
    "fact(6)",
    "gcd(84, 30)",
    "atan2(1, 1)",
];

fn build_payload(expression: &str) -> MessagePayload {
    match Parser::new(expression).parse() {
        Ok(value) => {
            let mut card = Card::new("🧮 Calculator")
                .text(format!("{expression} = {}", format_number(value)))
                .color(BLUE)
                .field("Expression", expression)
                .field("Result", format_number(value))
                .field("Rounded", format!("{value:.4}"));
            if value.is_finite() && value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
                let n = value as i64;
                card = card
                    .field("Integer", n.to_string())
                    .field("Hex", format!("#{:x}", n.unsigned_abs()))
                    .field("Binary", format!("{:b}", n.unsigned_abs()));
            }
            card = card.footer("All In One · calculator");
            MessagePayload::new().card(card).buttons(vec![
                Button::action("calc:example", "🎲 Example"),
                Button::action("help:page:1", "ℹ️ Help"),
            ])
        }
        Err(msg) => {
            let card = error_card("🧮 Calculator", "That expression didn't compute.")
                .field(
                    "Expression",
                    if expression.is_empty() {
                        "(empty)"
                    } else {
                        expression
                    },
                )
                .field("Error", msg)
                .field(
                    "Syntax",
                    "Numbers, + - * / % ^, parentheses, sqrt(), cbrt(), sin(), cos(), tan(), log(), ln(), log2(), log10(), exp(), fact(), min(), max(), pow(), hypot(), gcd(), lcm(), pi, e, tau, phi…",
                );
            MessagePayload::new().card(card).buttons(vec![
                Button::action("calc:example", "🎲 Example"),
                Button::action("help:page:1", "ℹ️ Help"),
            ])
        }
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        let expression = ctx.arg_str("expression").unwrap_or_default();
        ctx.reply(build_payload(&expression)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    if ctx.interaction.name == "calc:example" {
        let idx = {
            let mut rng = rand::rng();
            rng.random_range(0..EXAMPLES.len())
        };
        ctx.update(build_payload(EXAMPLES[idx])).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Parser;

    fn eval(expr: &str) -> Result<f64, String> {
        Parser::new(expr).parse()
    }

    #[test]
    fn arithmetic_and_precedence() {
        assert_eq!(eval("2+2*2").unwrap(), 6.0);
        assert_eq!(eval("(2+2)*2").unwrap(), 8.0);
        assert_eq!(eval("gcd(84, 30)").unwrap(), 6.0);
        assert_eq!(eval("lcm(4, 6)").unwrap(), 12.0);
        assert!((eval("atan2(1, 1)").unwrap() - std::f64::consts::FRAC_PI_4).abs() < 1e-9);
        assert_eq!(eval("10/4").unwrap(), 2.5);
        assert_eq!(eval("10%3").unwrap(), 1.0);
        assert_eq!(eval("-3+5").unwrap(), 2.0);
        assert_eq!(eval("2^3^2").unwrap(), 512.0);
        assert_eq!(eval("-2^2").unwrap(), -4.0);
    }

    #[test]
    fn functions_and_constants() {
        assert!((eval("sqrt(144)").unwrap() - 12.0).abs() < 1e-9);
        assert!((eval("sin(pi/2)").unwrap() - 1.0).abs() < 1e-9);
        assert!((eval("log(1000)").unwrap() - 3.0).abs() < 1e-9);
        assert!((eval("ln(e)").unwrap() - 1.0).abs() < 1e-9);
        assert_eq!(eval("min(3, 7) + max(1, 2)").unwrap(), 5.0);
        assert_eq!(eval("round(2.6)").unwrap(), 3.0);
        assert_eq!(eval("2e3 + 1").unwrap(), 2001.0);
        assert_eq!(eval("fact(5)").unwrap(), 120.0);
        assert_eq!(eval("trunc(2.9)").unwrap(), 2.0);
        assert!((eval("log10(100)").unwrap() - 2.0).abs() < 1e-9);
        assert!(eval("fact(-1)").is_err());
        assert!(eval("fact(2.5)").is_err());
    }

    #[test]
    fn rejects_bad_input() {
        assert!(eval("1/0").is_err());
        assert!(eval("sqrt(-1)").is_err());
        assert!(eval("2+").is_err());
        assert!(eval("(2+3").is_err());
        assert!(eval("foo(2)").is_err());
        assert!(eval("2 3").is_err());
        assert!(eval("").is_err());
    }
}
