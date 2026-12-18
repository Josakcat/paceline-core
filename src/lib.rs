//! Paceline's shared core (step 1 trial): one parser, called from Swift (Mac)
//! and C# (Windows) through UniFFI. Sync and data-only: no callbacks, no async.
//!
//! Ported from Paceline's `Fetch.swift` (`FreshLimits.usage(inLine:id:)`,
//! `windows(fromUsage:)`, `outcome(ofEmptyUsage:)`). The results must match the
//! Swift ones for every file in `fixtures/claude-usage`.

use serde_json::{Map, Value};
use std::collections::HashMap;

uniffi::setup_scaffolding!();

/// One limit window as the status line saves it: percent used and, when the
/// answer had a readable time, when it resets (Unix seconds, millisecond precision).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UsageWindow {
    pub used: f64,
    pub resets_at: Option<f64>,
}

/// What an answer with no numbers means. `Numbers` when there were some.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UsageOutcome {
    /// It had numbers (Swift: `.saved` once written).
    Numbers,
    /// It answered with no numbers (a 429, no network, an older CLI, a first request).
    Empty,
    /// No numbers, no plan and rate limits not available: logged out.
    SignedOut,
}

/// The `get_usage` answer for our request: its windows by key
/// (`five_hour`, `seven_day`, `seven_day_fable`) and what it means.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ClaudeUsageAnswer {
    pub windows: HashMap<String, UsageWindow>,
    pub outcome: UsageOutcome,
}

/// Never returned by the parser itself. It exists so the function is `throws`
/// in Swift: UniFFI wraps non-throwing calls in `try!`, which would turn a Rust
/// panic into a crash. With a Result, a panic arrives as a catchable error
/// (Swift `UniffiInternalError.rustPanic`, C# `PanicException`).
#[derive(Debug, uniffi::Error)]
pub enum CoreError {
    Internal { message: String },
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CoreError::Internal { message } => write!(f, "paceline_core: {message}"),
        }
    }
}

impl std::error::Error for CoreError {}

/// One stream-json line from `claude -p` → the answer to `request_id`, or None
/// when it isn't that answer (another line, another id, broken JSON).
/// Never panics on any input; the Result is only the panic path (see CoreError).
#[uniffi::export]
pub fn parse_claude_usage_line(line: String, request_id: String) -> Result<Option<ClaudeUsageAnswer>, CoreError> {
    Ok(parse(&line, &request_id))
}

fn parse(line: &str, request_id: &str) -> Option<ClaudeUsageAnswer> {
    let usage = usage_in_line(line, request_id)?;
    let empty = Map::new();
    let limits = usage.get("rate_limits").and_then(Value::as_object).unwrap_or(&empty);
    let windows = windows_from_usage(limits);
    let outcome = if windows.is_empty() { outcome_of_empty_usage(&usage) } else { UsageOutcome::Numbers };
    Some(ClaudeUsageAnswer { windows, outcome })
}

/// `usage(inLine:id:)`: a `control_response` whose `response.request_id` is ours
/// → `response.response` (an empty object when it's missing or not an object).
fn usage_in_line(line: &str, request_id: &str) -> Option<Map<String, Value>> {
    let message: Value = serde_json::from_str(&line).ok()?;
    let message = message.as_object()?;
    if message.get("type")?.as_str()? != "control_response" {
        return None;
    }
    let response = message.get("response")?.as_object()?;
    if response.get("request_id")?.as_str()? != request_id {
        return None;
    }
    Some(response.get("response").and_then(Value::as_object).cloned().unwrap_or_default())
}

/// `windows(fromUsage:)`: five_hour, seven_day and Fable's weekly cap, which comes
/// as a `model_scoped` row named "Fable" and is keyed `seven_day_fable`.
/// A top-level `seven_day_fable` is ignored, as in Swift (the row replaces it).
fn windows_from_usage(limits: &Map<String, Value>) -> HashMap<String, UsageWindow> {
    // Swift's `as? [[String: Any]]` fails as a whole if any row isn't an object.
    let scoped: Vec<&Map<String, Value>> = limits
        .get("model_scoped")
        .and_then(Value::as_array)
        .and_then(|rows| rows.iter().map(Value::as_object).collect::<Option<Vec<_>>>())
        .unwrap_or_default();
    let fable = scoped
        .into_iter()
        .find(|row| row.get("display_name").and_then(Value::as_str).map(|n| n.to_lowercase() == "fable").unwrap_or(false));

    let mut out = HashMap::new();
    for key in ["five_hour", "seven_day", "seven_day_fable"] {
        let window = if key == "seven_day_fable" { fable } else { limits.get(key).and_then(Value::as_object) };
        let Some(window) = window else { continue };
        let Some(used) = window.get("utilization").and_then(number) else { continue };
        let resets_at = window.get("resets_at").and_then(Value::as_str).and_then(parse_iso8601);
        out.insert(key.to_string(), UsageWindow { used, resets_at });
    }
    out
}

/// A JSON number as `NSNumber.doubleValue` reads it. JSONSerialization makes
/// true/false NSNumbers too (1/0), so they count, as they do in Swift.
fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

/// `outcome(ofEmptyUsage:)`: signed out only when `rate_limits_available` is
/// the boolean false and `subscription_type` is present and null.
fn outcome_of_empty_usage(response: &Map<String, Value>) -> UsageOutcome {
    let unavailable = matches!(response.get("rate_limits_available"), Some(Value::Bool(false)));
    let no_plan = matches!(response.get("subscription_type"), Some(Value::Null));
    if unavailable && no_plan { UsageOutcome::SignedOut } else { UsageOutcome::Empty }
}

/// `2026-11-08T06:40:00.287921+00:00` or `…Z` → Unix seconds. Like Apple's
/// ISO8601DateFormatter: fractions are cut to milliseconds, the zone is
/// `Z`, `±HH:MM`, `±HHMM` or `±HH`, and an out-of-range day rolls over.
fn parse_iso8601(text: &str) -> Option<f64> {
    let b = text.as_bytes();
    let digits = |from: usize, count: usize| -> Option<i64> {
        let part = b.get(from..from + count)?;
        part.iter().all(u8::is_ascii_digit).then(|| part.iter().fold(0i64, |n, d| n * 10 + i64::from(d - b'0')))
    };
    let at = |i: usize, c: u8| b.get(i) == Some(&c);
    if !(at(4, b'-') && at(7, b'-') && at(10, b'T') && at(13, b':') && at(16, b':')) {
        return None;
    }
    let (year, month, day) = (digits(0, 4)?, digits(5, 2)?, digits(8, 2)?);
    let (hour, minute, second) = (digits(11, 2)?, digits(14, 2)?, digits(17, 2)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 24 || minute > 59 || second > 59 {
        return None;
    }
    let mut i = 19;
    let mut millis = 0i64;
    if at(i, b'.') {
        i += 1;
        let start = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == start {
            return None;
        }
        let frac = &b[start..i];
        for k in 0..3 {
            millis = millis * 10 + frac.get(k).map(|d| i64::from(d - b'0')).unwrap_or(0);
        }
    }
    let offset = match b.get(i)? {
        b'Z' if i + 1 == b.len() => 0,
        sign @ (b'+' | b'-') => {
            let hours = digits(i + 1, 2)?;
            let rest = &b[i + 3..];
            let minutes = match rest {
                [] => 0,
                [b':', ..] if rest.len() == 3 => digits(i + 4, 2)?,
                _ if rest.len() == 2 => digits(i + 3, 2)?,
                _ => return None,
            };
            let seconds = (hours * 60 + minutes) * 60;
            if *sign == b'+' { seconds } else { -seconds }
        }
        _ => return None,
    };
    let days = days_from_civil(year, month, 1) + day - 1;
    let whole = days * 86_400 + hour * 3600 + minute * 60 + second - offset;
    Some(whole as f64 + millis as f64 / 1000.0)
}

/// Days since 1970-01-01 (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_match_apples_formatter() {
        // Values printed by ISO8601DateFormatter on macOS (see README).
        assert_eq!(parse_iso8601("2026-11-08T06:40:00Z"), Some(1794120000.0));
        assert_eq!(parse_iso8601("2026-11-08T06:40:00.287921+00:00"), Some(1794120000.287));
        assert_eq!(parse_iso8601("2026-11-08T06:40:00+07:00"), Some(1794094800.0));
        assert_eq!(parse_iso8601("2026-11-08T06:40:00+0000"), Some(1794120000.0));
        assert_eq!(parse_iso8601("2026-11-08T06:40:00+07"), Some(1794094800.0));
        assert_eq!(parse_iso8601("2026-02-30T06:40:00Z"), Some(1772433600.0));
        assert_eq!(parse_iso8601("1969-12-31T23:59:59.5Z"), Some(-0.5));
        for bad in ["2026-11-08T06:40:00", "2026-11-08 06:40:00Z", "2026-11-08T06:40Z", "2026-11-08T06:40:00.Z", "2026-11-08T06:40:60Z", "", "é"] {
            assert_eq!(parse_iso8601(bad), None, "{bad}");
        }
    }

    #[test]
    fn odd_input_never_panics() {
        for line in ["", "null", "[]", "{", "\u{0}", "{\"type\":\"control_response\",\"response\":[]}", "9".repeat(5000).as_str()] {
            assert_eq!(parse_claude_usage_line(line.to_string(), "x".into()).unwrap(), None);
        }
    }
}
