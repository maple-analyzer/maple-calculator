//! How numbers are written for the player, as plain text, so a rounding rule lives here once.
//! No colours, no layout. Meso amounts are written as on the star force page.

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

/// Meso in the largest unit it reaches once rounded: 조 / 억 with one decimal, 만 and plain
/// meso whole. "2.9조", "80.3억", "700만", "3,000메소"; 99,995,000 is "1.0억", not "10,000만".
pub fn meso(amount: f64) -> String {
    // (unit, name, whether it takes a decimal), largest first
    const UNITS: [(i64, &str, bool); 4] = [(JO, "조", true), (EOK, "억", true), (MAN, "만", false), (1, "메소", false)];
    let amount = amount.max(0.0);
    for (unit, name, decimal) in UNITS {
        let scale = if decimal { 10.0 } else { 1.0 };
        let scaled = (amount * scale / unit as f64).round();
        if scaled < scale && unit > 1 {
            continue;
        }
        let scaled = scaled as u64;
        return if decimal {
            format!("{}.{}{name}", num(scaled / 10), scaled % 10)
        } else {
            format!("{}{name}", num(scaled))
        };
    }
    unreachable!("the last unit takes any amount")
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
    if text.trim().is_empty() { Ok(default) } else { parse_meso(text) }
}

/// An amount of meso the player types, separators allowed: "7,000,000".
pub fn parse_meso(text: &str) -> Result<i64, BadAmount> {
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

/// A share as a whole percent, as an event is named: "20%".
pub fn whole_percent(share: f64) -> String {
    format!("{}%", (share * 100.0).round())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(meso(2_856_651_000_000.0), "2.9조");
        assert_eq!(meso(8_032_000_000.0), "80.3억");
        assert_eq!(meso(99_995_000.0), "1.0억");
        assert_eq!(meso(7_000_000.0), "700만");
        assert_eq!(full_meso(10_000_000), "1000만 메소");
        assert_eq!(full_meso(7_000_500), "700만 500메소");
        assert_eq!(meso(0.0), "0메소");
        assert_eq!(meso(9_999_999_950_000.0), "10.0조");
        assert_eq!(meso(3_000.0), "3,000메소");
        assert_eq!(meso(5_000.0), "1만");
        assert_eq!(parse_meso(" 7,000,000 "), Ok(7_000_000));
        assert_eq!(amount_or(" ", 5), Ok(5));
        assert_eq!(parse_meso("-1"), Err(BadAmount::NotNumber));
        assert_eq!(parse_meso("99999999999999999999"), Err(BadAmount::TooLarge));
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
        assert_eq!(level(7.26), "7.3");
    }
}
