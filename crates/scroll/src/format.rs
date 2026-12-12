//! How numbers are written for the player, as plain text. The TUI and the website both show
//! these strings, so a rounding rule lives here once. No colours, no layout.

/// Whole number with thousands separators, e.g. 216810.97 -> "216,811".
pub fn num(value: f64) -> String {
    let digits = format!("{:.0}", value.abs());
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    if value < 0.0 && digits != "0" {
        grouped.insert(0, '-');
    }
    grouped
}

/// Thousandths in a typed decimal (a weight, a score): three places are kept.
pub const THOUSANDTHS: i64 = 1000;

/// Largest value a typed decimal may have.
pub const MAX_WHOLE: i64 = 1_000_000;

/// A typed nonnegative decimal with a whole part and at most three places, in thousandths:
/// "3.5" -> 3500. Surrounding blanks and separators are dropped. None when it is anything else
/// or above `MAX_WHOLE`. The same rule as `chuop::fixed::Milli::parse`.
pub fn parse_decimal(text: &str) -> Option<i64> {
    let text = text.trim().replace(',', "");
    let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(part) || part.len() > 3 {
        return None;
    }
    let whole: i64 = whole.parse().ok()?;
    let part: i64 = format!("{part:0<3}").parse().ok()?;
    let units = whole.checked_mul(THOUSANDTHS)?.checked_add(part)?;
    (units <= MAX_WHOLE * THOUSANDTHS).then_some(units)
}

/// Thousandths written back as a decimal without trailing zeros: 3500 -> "3.5", 2000 -> "2".
pub fn decimal(thousandths: i64) -> String {
    let whole = num((thousandths / THOUSANDTHS) as f64);
    let part = thousandths % THOUSANDTHS;
    if part == 0 {
        return whole;
    }
    let digits = format!("{part:03}");
    format!("{whole}.{}", digits.trim_end_matches('0'))
}

/// A whole amount of meso the player types, separators allowed: "1,500" -> 1500. None when it
/// is not a whole nonnegative number.
pub fn parse_meso(text: &str) -> Option<u64> {
    let digits = text.trim().replace(',', "");
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

const MAN: f64 = 1e4;
const EOK: f64 = 1e8;
const JO: f64 = 1e12;

/// An expected amount of meso: whole 만 below 1억 ("6,000만"), else 억 or 조 with one decimal
/// ("3.6억"); under 1만 in full ("500메소"). The unit is chosen after rounding, so 99,995,000 is
/// "1.0억".
pub fn meso(amount: f64) -> String {
    let amount = amount.max(0.0);
    if amount.round() < MAN {
        return format!("{}메소", num(amount));
    }
    let man = (amount / MAN).round();
    if man < EOK / MAN {
        return format!("{}만", num(man));
    }
    let tenths = |unit: f64| (amount * 10.0 / unit).round();
    let (tenths, name) = if tenths(EOK) < 10.0 * JO / EOK { (tenths(EOK), "억") } else { (tenths(JO), "조") };
    format!("{}.{}{name}", num((tenths / 10.0).floor()), tenths as u64 % 10)
}

/// An expected count of items, two places: "1.25장".
pub fn count(value: f64, unit: &str) -> String {
    format!("{value:.2}{unit}")
}

/// A chance as a percent with two places, or "0.01% 미만" below what that shows.
pub fn percent(chance: f64) -> String {
    if chance < 0.00005 {
        return "0.01% 미만".to_string();
    }
    format!("{:.2}%", chance * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals() {
        assert_eq!(parse_decimal("3.5"), Some(3500));
        assert_eq!(parse_decimal(" 1,000 "), Some(1_000_000));
        assert_eq!(parse_decimal(".25"), None);
        assert_eq!(parse_decimal("1000000"), Some(1_000_000_000));
        assert_eq!(parse_decimal("1000000.001"), None);
        assert_eq!(parse_decimal("2."), Some(2000));
        assert_eq!(parse_decimal("0.1234"), None);
        assert_eq!(parse_decimal("-1"), None);
        assert_eq!(parse_decimal(""), None);
        assert_eq!(parse_decimal("."), None);
        assert_eq!(decimal(3500), "3.5");
        assert_eq!(decimal(2000), "2");
        assert_eq!(decimal(125), "0.125");
        assert_eq!(decimal(1_234_000), "1,234");
    }

    #[test]
    fn meso_units() {
        assert_eq!(meso(500.0), "500메소");
        assert_eq!(meso(500_000.0), "50만");
        assert_eq!(meso(363_146_138.0), "3.6억");
        assert_eq!(meso(99_995_000.0), "1.0억");
        assert_eq!(meso(36_530_250_795.0), "365.3억");
        assert_eq!(meso(2.5e12), "2.5조");
        assert_eq!(parse_meso("1,500"), Some(1500));
        assert_eq!(parse_meso("1.5"), None);
    }
}
