//! How numbers are written for the player, as plain text, so a rounding rule lives here once.
//! No colours, no layout.

const MAN: i64 = 10_000;
const EOK: i64 = 100_000_000;
const JO: i64 = 1_000_000_000_000;

/// Whole number with thousands separators, e.g. 216811 -> "216,811".
pub fn num(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    grouped
}

/// Meso written out in full, unit by unit, the zero ones left out: "1000만 메소", "700만 메소".
pub fn full_meso(amount: i64) -> String {
    let mut parts = Vec::new();
    let mut rest = amount.max(0);
    for (unit, name) in [(JO, "조"), (EOK, "억"), (MAN, "만")] {
        if rest >= unit {
            parts.push(format!("{}{name}", rest / unit));
            rest %= unit;
        }
    }
    // a bare number takes 메소 straight after it, a unit word a space before it
    let tail = if rest > 0 || parts.is_empty() { format!("{rest}메소") } else { "메소".to_string() };
    parts.push(tail);
    parts.join(" ")
}

/// Why a typed amount does not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadAmount {
    /// Not a whole nonnegative number.
    NotNumber,
    /// Digits only, but past what an `i64` holds.
    TooLarge,
}

/// An amount the player types, `default` while the box is empty.
pub fn amount_or(text: &str, default: i64) -> Result<i64, BadAmount> {
    if text.trim().is_empty() { Ok(default) } else { parse_amount(text) }
}

/// An amount the player types (meso, fragments), separators allowed: "7,000,000".
pub fn parse_amount(text: &str) -> Result<i64, BadAmount> {
    let digits = text.trim().replace(',', "");
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(BadAmount::NotNumber);
    }
    digits.parse().map_err(|_| BadAmount::TooLarge)
}

/// A count that is an expectation, with one decimal below 100 ("2.4개") and whole above
/// ("408,093개").
pub fn count(value: f64, unit: &str) -> String {
    if (value * 10.0).round() < 1000.0 {
        format!("{value:.1}{unit}")
    } else {
        format!("{}{unit}", num(value.round() as u64))
    }
}

/// A level that is an expectation: "7.3".
pub fn level(value: f64) -> String {
    format!("{value:.1}")
}

/// A chance with three significant digits (at least one decimal), so a rare goal still reads:
/// "35.0%", "1.31%", "0.0400%", "0.000236%". The decimals are chosen after rounding, so
/// 9.9996% is "10.0%".
pub fn percent(chance: f64) -> String {
    let p = chance * 100.0;
    if p <= 0.0 {
        return "0.0%".to_string();
    }
    // three significant digits, capped so a vanishing chance does not run on
    let decimals = |p: f64| (2 - p.log10().floor() as i32).clamp(1, 12);
    let d = decimals(p);
    let rounded = (p * 10f64.powi(d)).round() / 10f64.powi(d);
    let d = d.min(decimals(rounded)) as usize;
    format!("{p:.d$}%")
}

/// The chance of meeting the goal within a budget, with one decimal: "37.2%". What rounds to
/// 100.0% or 0.0% without being certain or hopeless says so instead: "99.9% 이상", "0.1% 미만".
pub fn chance(p: f64) -> String {
    let tenths = (p * 1000.0).round();
    if p >= 1.0 {
        "100%".to_string()
    } else if tenths >= 1000.0 {
        "99.9% 이상".to_string()
    } else if p > 0.0 && tenths < 1.0 {
        "0.1% 미만".to_string()
    } else {
        format!("{:.1}%", tenths / 10.0)
    }
}

/// A fragment count on a figure's axis: in 억 or 만 once the axis reaches them, with as many
/// decimals as the step between ticks needs. "2,500", "40만", "1.5억".
pub fn fragment_tick(value: f64, step: f64, high: f64) -> String {
    let (unit, name) = if high >= 1e8 {
        (1e8, "억")
    } else if high >= 1e5 {
        (1e4, "만")
    } else {
        (1.0, "")
    };
    if value <= 0.0 {
        return "0".to_string();
    }
    let (value, step) = (value / unit, step / unit);
    let decimals = if step >= 1.0 { 0 } else { (-step.log10().floor()) as usize };
    if decimals == 0 {
        return format!("{}{name}", num(value.round() as u64));
    }
    format!("{value:.decimals$}{name}")
}

/// A share as a whole percent, as an event is named: "20%".
pub fn whole_percent(share: f64) -> String {
    format!("{}%", (share * 100.0).round())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(full_meso(10_000_000), "1000만 메소");
        assert_eq!(full_meso(7_000_500), "700만 500메소");
        assert_eq!(parse_amount(" 7,000,000 "), Ok(7_000_000));
        assert_eq!(amount_or(" ", 5), Ok(5));
        assert_eq!(parse_amount("-1"), Err(BadAmount::NotNumber));
        assert_eq!(parse_amount("99999999999999999999"), Err(BadAmount::TooLarge));
        assert_eq!(count(408_093.4, "개"), "408,093개");
        assert_eq!(count(2.43, "번"), "2.4번");
        assert_eq!(percent(0.35), "35.0%");
        assert_eq!(percent(0.013055), "1.31%");
        assert_eq!(percent(0.0003998), "0.0400%");
        assert_eq!(percent(0.001163), "0.116%");
        assert_eq!(percent(0.099996), "10.0%");
        assert_eq!(percent(0.00099996), "0.100%");
        assert_eq!(percent(0.0000023555), "0.000236%");
        assert_eq!(percent(1.0), "100.0%");
        assert_eq!(whole_percent(0.2), "20%");
        assert_eq!(chance(0.3724), "37.2%");
        assert_eq!(chance(0.99996), "99.9% 이상");
        assert_eq!(chance(1.0), "100%");
        assert_eq!(chance(0.00004), "0.1% 미만");
        assert_eq!(chance(0.0), "0.0%");
        assert_eq!(fragment_tick(2500.0, 500.0, 4000.0), "2,500");
        assert_eq!(fragment_tick(0.0, 100_000.0, 2e6), "0");
        assert_eq!(fragment_tick(400_000.0, 100_000.0, 2e6), "40만");
        assert_eq!(fragment_tick(150_000_000.0, 50_000_000.0, 6e8), "1.5억");
        assert_eq!(level(7.26), "7.3");
    }
}
