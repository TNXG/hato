//! RFC 2822 date parsing and display-time formatting for local maildir files.

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// Parse an RFC 2822 `Date` header into Unix seconds, returning `None` when malformed.
pub(super) fn parse_rfc2822_epoch(date: &str) -> Option<i64> {
    let trimmed = date.trim();
    if trimmed.is_empty() {
        return None;
    }
    let rest = trimmed
        .split_once(',')
        .map_or(trimmed, |(_, after)| after.trim());
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    if tokens.len() < 5 {
        return None;
    }
    let day: i64 = tokens[0].parse().ok()?;
    let month = month_number(tokens[1])?;
    let year_token = tokens[2];
    let raw_year: i64 = year_token.parse().ok()?;
    let year = match year_token.len() {
        2 => {
            if raw_year < 50 {
                2000 + raw_year
            } else {
                1900 + raw_year
            }
        }
        4 => raw_year,
        _ => return None,
    };
    if !(1..=9999).contains(&year) {
        return None;
    }
    if day < 1 || day > days_in_month(year, month) {
        return None;
    }
    let (hour, minute, second) = parse_time(tokens[3])?;
    let offset = parse_zone(tokens[4])?;
    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second - offset)
}

/// Format `HH:MM` from a positive epoch, falling back to the raw header text.
pub(super) fn format_display_time(epoch: i64, date_header: Option<&str>) -> String {
    if epoch > 0 {
        let seconds_of_day = epoch.rem_euclid(86_400);
        return format!("{:02}:{:02}", seconds_of_day / 3_600, (seconds_of_day % 3_600) / 60);
    }
    date_header.map(|value| value.trim().to_owned()).unwrap_or_default()
}

fn month_number(month: &str) -> Option<i64> {
    let lowered = month.to_ascii_lowercase();
    let index = MONTHS.iter().position(|candidate| *candidate == lowered)?;
    i64::try_from(index).ok().map(|value| value + 1)
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Days since 1970-01-01 using Howard Hinnant's civil calendar algorithm.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era =
        year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn parse_time(value: &str) -> Option<(i64, i64, i64)> {
    let mut parts = value.split(':');
    let hour: i64 = parts.next()?.parse().ok()?;
    let minute: i64 = parts.next()?.parse().ok()?;
    let second: i64 = match parts.next() {
        Some(token) => token.parse().ok()?,
        None => 0,
    };
    if parts.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    Some((hour, minute, second))
}

fn parse_zone(value: &str) -> Option<i64> {
    let upper = value.to_ascii_uppercase();
    match upper.as_str() {
        "UT" | "UTC" | "GMT" | "Z" => return Some(0),
        "EST" => return Some(-5 * 3_600),
        "EDT" => return Some(-4 * 3_600),
        "CST" => return Some(-6 * 3_600),
        "CDT" => return Some(-5 * 3_600),
        "MST" => return Some(-7 * 3_600),
        "MDT" => return Some(-6 * 3_600),
        "PST" => return Some(-8 * 3_600),
        "PDT" => return Some(-7 * 3_600),
        _ => {}
    }
    let bytes = upper.as_bytes();
    if bytes.len() < 5 || !matches!(bytes[0], b'+' | b'-') {
        return None;
    }
    let sign = if bytes[0] == b'+' { 1 } else { -1 };
    let digits: String = upper[1..].chars().filter(|ch| *ch != ':').collect();
    if digits.len() != 4 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let hours: i64 = digits[0..2].parse().ok()?;
    let minutes: i64 = digits[2..4].parse().ok()?;
    if hours > 23 || minutes > 59 {
        return None;
    }
    Some(sign * (hours * 3_600 + minutes * 60))
}
