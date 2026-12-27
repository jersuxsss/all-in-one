use chrono::{DateTime, Utc};
use rand::Rng;

/// Matador snowflakes count milliseconds since 2026-01-01T00:00:00Z.
pub const MATADOR_EPOCH_MS: i64 = 1_767_225_600_000;

pub fn snowflake_time(id: &str) -> Option<DateTime<Utc>> {
    let raw: u64 = id.parse().ok()?;
    let ms = ((raw >> 22) as i64) + MATADOR_EPOCH_MS;
    DateTime::from_timestamp_millis(ms)
}

pub fn human_time(dt: DateTime<Utc>) -> String {
    dt.format("%Y-%m-%d %H:%M UTC").to_string()
}

pub fn human_ts(ts: i64) -> String {
    DateTime::from_timestamp(ts, 0)
        .map(human_time)
        .unwrap_or_else(|| ts.to_string())
}

pub fn format_duration(secs: i64) -> String {
    let secs = secs.max(0);
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let minutes = (secs % 3_600) / 60;
    let seconds = secs % 60;
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{days}d"));
    }
    if hours > 0 {
        parts.push(format!("{hours}h"));
    }
    if minutes > 0 {
        parts.push(format!("{minutes}m"));
    }
    if seconds > 0 && days == 0 {
        parts.push(format!("{seconds}s"));
    }
    if parts.is_empty() {
        "0s".to_string()
    } else {
        parts.join(" ")
    }
}

pub fn parse_duration(input: &str) -> Option<i64> {
    let mut total: i64 = 0;
    let mut num: i64 = 0;
    let mut has_num = false;
    let mut any = false;
    for ch in input.chars() {
        if ch.is_ascii_digit() {
            num = num.checked_mul(10)?.checked_add(ch.to_digit(10)? as i64)?;
            has_num = true;
        } else if ch.is_whitespace() {
            continue;
        } else {
            if !has_num {
                return None;
            }
            let mult = match ch.to_ascii_lowercase() {
                's' => 1,
                'm' => 60,
                'h' => 3_600,
                'd' => 86_400,
                'w' => 604_800,
                _ => return None,
            };
            total = total.checked_add(num.checked_mul(mult)?)?;
            num = 0;
            has_num = false;
            any = true;
        }
    }
    if has_num || !any {
        return None;
    }
    Some(total)
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let cut: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{cut}…")
}

pub fn plural(n: usize, singular: &str, plural: &str) -> String {
    if n == 1 {
        singular.to_string()
    } else {
        plural.to_string()
    }
}

pub fn short_id() -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::thread_rng();
    (0..6)
        .map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char)
        .collect()
}

pub fn format_number(value: f64) -> String {
    if value.is_nan() || value.is_infinite() {
        return value.to_string();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    if value.fract() == 0.0 && value.abs() < 1e15 {
        return format!("{value:.0}");
    }
    let abs = value.abs();
    if abs >= 1e15 || abs < 1e-6 {
        return format!("{value:.6e}");
    }
    let mut s = format!("{value:.10}");
    while s.contains('.') && s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s
}

fn group_thousands(digits: &str) -> String {
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn format_money(value: f64) -> String {
    if value.is_nan() || value.is_infinite() {
        return value.to_string();
    }
    let s = format!("{value:.2}");
    let (int_part, dec) = s.split_once('.').unwrap_or((&s, "00"));
    let neg = int_part.starts_with('-');
    let digits = int_part.trim_start_matches('-');
    format!(
        "{}{}.{}",
        if neg { "-" } else { "" },
        group_thousands(digits),
        dec
    )
}

pub fn format_int(value: i64) -> String {
    let neg = value < 0;
    let digits = value.unsigned_abs().to_string();
    format!("{}{}", if neg { "-" } else { "" }, group_thousands(&digits))
}

pub fn format_compact(value: f64) -> String {
    if value.is_nan() || value.is_infinite() {
        return value.to_string();
    }
    let abs = value.abs();
    if abs >= 1e12 {
        format!("{:.2}T", value / 1e12)
    } else if abs >= 1e9 {
        format!("{:.2}B", value / 1e9)
    } else if abs >= 1e6 {
        format!("{:.2}M", value / 1e6)
    } else if abs >= 1e3 {
        format!("{:.1}K", value / 1e3)
    } else {
        format_money(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_durations() {
        assert_eq!(parse_duration("30s"), Some(30));
        assert_eq!(parse_duration("10m"), Some(600));
        assert_eq!(parse_duration("2h"), Some(7200));
        assert_eq!(parse_duration("1d"), Some(86400));
        assert_eq!(parse_duration("1h30m"), Some(5400));
        assert_eq!(parse_duration("1w"), Some(604800));
        assert_eq!(parse_duration("10"), None);
        assert_eq!(parse_duration("abc"), None);
        assert_eq!(parse_duration(""), None);
    }

    #[test]
    fn formats_durations() {
        assert_eq!(format_duration(0), "0s");
        assert_eq!(format_duration(45), "45s");
        assert_eq!(format_duration(90), "1m 30s");
        assert_eq!(format_duration(3661), "1h 1m 1s");
        assert_eq!(format_duration(90000), "1d 1h");
    }

    #[test]
    fn snowflakes_match_matador_epoch() {
        let dt = snowflake_time("130667383365828609").unwrap();
        assert_eq!(dt.format("%Y-%m-%d").to_string(), "2026-12-27");
        assert_eq!(snowflake_time("not-a-number"), None);
    }

    #[test]
    fn formats_numbers() {
        assert_eq!(format_number(4.0), "4");
        assert_eq!(format_number(4.5), "4.5");
        assert_eq!(format_number(0.1 + 0.2), "0.3");
        assert_eq!(format_number(-0.0), "0");
    }

    #[test]
    fn truncates_on_char_boundaries() {
        assert_eq!(truncate("hello", 10), "hello");
        assert_eq!(truncate("hello world", 8), "hello w…");
        assert_eq!(truncate("ñandú", 4), "ñan…");
    }

    #[test]
    fn formats_money_and_compact_numbers() {
        assert_eq!(format_money(1234567.5), "1,234,567.50");
        assert_eq!(format_money(-42.0), "-42.00");
        assert_eq!(format_int(49359198), "49,359,198");
        assert_eq!(format_compact(997_312_319_664.0), "997.31B");
        assert_eq!(format_compact(2_500_000.0), "2.50M");
    }

    #[test]
    fn short_ids_are_six_chars() {
        let id = short_id();
        assert_eq!(id.len(), 6);
        assert!(
            id.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        );
    }
}
