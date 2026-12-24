//! Reading and writing amounts and dates as text. Not covered by proofs.

use crate::core::{Date, Every};

/// Formats whole cents, e.g. -50000 as "-500.00".
pub fn money(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let a = cents.unsigned_abs();
    format!("{sign}{}.{:02}", a / 100, a % 100)
}

/// Reads an amount such as "-500", "2500.5" or "+12.34" as whole cents.
pub fn parse_money(s: &str) -> Option<i64> {
    let (negative, body) = match s.as_bytes().first()? {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    let (whole, frac) = body.split_once('.').unwrap_or((body, ""));
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(frac) || frac.len() > 2 {
        return None;
    }
    if body.contains('.') && frac.is_empty() {
        return None;
    }
    let frac_cents: i64 = match frac.len() {
        0 => 0,
        1 => frac.parse::<i64>().ok()? * 10,
        _ => frac.parse().ok()?,
    };
    let cents = whole.parse::<i64>().ok()?.checked_mul(100)?.checked_add(frac_cents)?;
    Some(if negative { -cents } else { cents })
}

pub fn amount(s: &str) -> Result<i64, String> {
    parse_money(s).ok_or(format!("`{s}` is not an amount like 2500.00 or -500.00"))
}

pub fn day(s: &str) -> Result<i64, String> {
    Date::parse(s)
        .and_then(Date::to_day)
        .ok_or(format!("`{s}` is not a date that exists, written as YYYY-MM-DD"))
}

pub fn date(s: &str) -> Result<Date, String> {
    Date::parse(s)
        .filter(|d| d.to_day().is_some())
        .ok_or(format!("`{s}` is not a date that exists, written as YYYY-MM-DD"))
}

/// An interval such as `month`, `2weeks` or `yearly`.
pub fn every(s: &str) -> Result<Every, String> {
    let bad = || format!("`{s}` is not an interval like month, 2weeks, 3months or year");
    let digits = s.chars().take_while(char::is_ascii_digit).count();
    let n: u64 = if digits == 0 { 1 } else { s[..digits].parse().map_err(|_| bad())? };
    match s[digits..].trim_start_matches('-') {
        "day" | "days" => Ok(Every::Days(n)),
        "week" | "weeks" => Ok(Every::Weeks(n)),
        "month" | "months" => Ok(Every::Months(n)),
        "year" | "years" => Ok(Every::Years(n)),
        "daily" if digits == 0 => Ok(Every::Days(1)),
        "weekly" if digits == 0 => Ok(Every::Weeks(1)),
        "monthly" if digits == 0 => Ok(Every::Months(1)),
        "yearly" if digits == 0 => Ok(Every::Years(1)),
        _ => Err(bad()),
    }
}

/// Today's date in the local time zone, as a day number.
pub fn today() -> i64 {
    use chrono::Datelike;
    let now = chrono::Local::now().date_naive();
    Date { year: now.year() as i64, month: now.month() as i64, day: now.day() as i64 }
        .to_day()
        .expect("the system clock gives a date that exists")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_text() {
        assert_eq!(every("month"), Ok(Every::Months(1)));
        assert_eq!(every("3months"), Ok(Every::Months(3)));
        assert_eq!(every("2-weeks"), Ok(Every::Weeks(2)));
        assert_eq!(every("yearly"), Ok(Every::Years(1)));
        assert_eq!(every("10days"), Ok(Every::Days(10)));
        for bad in ["", "3", "2monthly", "fortnight", "-1month", "99999999999999999999days"] {
            assert!(every(bad).is_err(), "{bad}");
        }
        assert!(date("2027-02-29").is_err());
        assert!(date("2028-02-29").is_ok());
    }

    #[test]
    fn money_text() {
        assert_eq!(parse_money("2500.00"), Some(250_000));
        assert_eq!(parse_money("-500"), Some(-50_000));
        assert_eq!(parse_money("+12.5"), Some(1_250));
        assert_eq!(parse_money("0.07"), Some(7));
        assert_eq!(parse_money("-0.07"), Some(-7));
        for bad in ["", "-", "12.", ".5", "1.234", "1,50", "1e3", "12.-5", "99999999999999999999"] {
            assert_eq!(parse_money(bad), None, "{bad}");
        }
        assert_eq!(money(-7), "-0.07");
        assert_eq!(money(250_000), "2500.00");
        assert_eq!(money(i64::MIN), "-92233720368547758.08");
    }
}
