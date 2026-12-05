//! Tiny RFC 3339 parser and "3h ago" formatting, integer-only.

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's
/// `days_from_civil`).
pub const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Unix seconds for a UTC calendar time.
pub const fn unix_seconds(
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
) -> i64 {
    days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second
}

/// Parses the timestamps Miniflux emits (`2026-12-01T10:00:00Z`,
/// `2026-12-01T10:00:00.123+02:00`) into Unix seconds.
pub fn parse_rfc3339(s: &str) -> Option<i64> {
    let num = |from: usize, to: usize| -> Option<i64> {
        let part = s.get(from..to)?;
        if part.bytes().all(|b| b.is_ascii_digit()) {
            part.parse().ok()
        } else {
            None
        }
    };
    let sep = |at: usize, allowed: &[u8]| s.as_bytes().get(at).is_some_and(|b| allowed.contains(b));
    if !(sep(4, b"-") && sep(7, b"-") && sep(10, b"Tt ") && sep(13, b":") && sep(16, b":")) {
        return None;
    }
    let (year, month, day) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hour, minute, second) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }

    let mut rest = s.get(19..)?;
    if let Some(fraction) = rest.strip_prefix('.') {
        rest = fraction.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    let offset = match rest {
        "Z" | "z" => 0,
        _ => {
            let sign = match rest.as_bytes().first()? {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            if rest.len() != 6 || rest.as_bytes().get(3) != Some(&b':') {
                return None;
            }
            let hh: i64 = rest.get(1..3)?.parse().ok()?;
            let mm: i64 = rest.get(4..6)?.parse().ok()?;
            sign * (hh * 3_600 + mm * 60)
        }
    };
    Some(unix_seconds(year, month, day, hour, minute, second) - offset)
}

/// Compact Feedly-style age: `now`, `5m`, `3h`, `2d`, `4mo`, `1y`.
pub fn relative_age(seconds: i64) -> String {
    const MINUTE: i64 = 60;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    let s = seconds.max(0);
    match s {
        _ if s < MINUTE => "now".to_owned(),
        _ if s < HOUR => format!("{}m", s / MINUTE),
        _ if s < DAY => format!("{}h", s / HOUR),
        _ if s < 30 * DAY => format!("{}d", s / DAY),
        _ if s < 365 * DAY => format!("{}mo", s / (30 * DAY)),
        _ => format!("{}y", s / (365 * DAY)),
    }
}

/// Current Unix time in seconds, read from the browser clock.
#[cfg(target_arch = "wasm32")]
pub fn now() -> i64 {
    let d = js_sys::Date::new_0();
    unix_seconds(
        i64::from(d.get_utc_full_year()),
        i64::from(d.get_utc_month()) + 1,
        i64::from(d.get_utc_date()),
        i64::from(d.get_utc_hours()),
        i64::from(d.get_utc_minutes()),
        i64::from(d.get_utc_seconds()),
    )
}

/// Current Unix time in seconds (native builds: tests and lints only).
#[cfg(not(target_arch = "wasm32"))]
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_and_known_dates() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(parse_rfc3339("2026-12-05T00:00:00Z"), Some(1_796_428_800));
    }

    #[test]
    fn offsets_and_fractions() {
        let utc = parse_rfc3339("2026-12-01T10:00:00Z");
        assert_eq!(parse_rfc3339("2026-12-01T12:00:00+02:00"), utc);
        assert_eq!(parse_rfc3339("2026-12-01T03:00:00.123456-07:00"), utc);
        assert_eq!(parse_rfc3339("2026-12-01 10:00:00.5z"), utc);
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(parse_rfc3339(""), None);
        assert_eq!(parse_rfc3339("2026-13-01T10:00:00Z"), None);
        assert_eq!(parse_rfc3339("2026-12-01T10:00:00"), None);
        assert_eq!(parse_rfc3339("2026-12-01T10:00:00+0200"), None);
        assert_eq!(parse_rfc3339("+026-12-01T10:00:00Z"), None);
    }

    #[test]
    fn ages() {
        assert_eq!(relative_age(-5), "now");
        assert_eq!(relative_age(59), "now");
        assert_eq!(relative_age(60 * 5), "5m");
        assert_eq!(relative_age(3_600 * 3), "3h");
        assert_eq!(relative_age(86_400 * 2), "2d");
        assert_eq!(relative_age(86_400 * 65), "2mo");
        assert_eq!(relative_age(86_400 * 800), "2y");
    }
}
