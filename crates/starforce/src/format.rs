//! How numbers are written for the player, as plain text, so a rounding rule lives here once.
//! No colours, no layout.
//!
//! A guaranteed range is written outwards (its lower end rounded down, its upper end up), so
//! the text never claims more than the range does.

pub const MAN: i64 = 10_000;
pub const EOK: i64 = 100_000_000;
pub const JO: i64 = 1_000_000_000_000;

/// Which way a value is rounded to the digits shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toward {
    Nearest,
    Down,
    Up,
}

fn round(x: f64, toward: Toward) -> f64 {
    match toward {
        Toward::Nearest => x.round(),
        // a hair of slack, so 12.000000001 tenths is not pushed to 13
        Toward::Down => (x + 1e-9).floor(),
        Toward::Up => (x - 1e-9).ceil(),
    }
}

/// Whole number with thousands separators, e.g. 216811 -> "216,811".
pub fn num(value: u64) -> String {
    group(&value.to_string())
}

/// An amount being typed, grouped as it goes: "3500000" -> "3,500,000". Digits are kept as
/// typed (a leading 0 too), so the cursor can be put back after the same digit. None when
/// it is empty or holds anything but digits and separators: it is left as typed.
pub fn typing(text: &str) -> Option<String> {
    let digits = text.replace(',', "");
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then(|| group(&digits))
}

fn group(digits: &str) -> String {
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    grouped
}

/// `amount` in `unit`s with one decimal: "10.2억".
fn one_decimal(amount: f64, unit: i64, name: &str, toward: Toward) -> String {
    let tenths = round(amount * 10.0 / unit as f64, toward).max(0.0) as u64;
    format!("{}.{}{name}", num(tenths / 10), tenths % 10)
}

/// Meso in the largest of 조 / 억 with one decimal, or whole 만 below 1억. The unit is chosen
/// after rounding, so 99,995,000 is "1.0억", not "10,000만".
pub fn meso(amount: f64, toward: Toward) -> String {
    let man = round(amount / MAN as f64, toward).max(0.0);
    if man < (EOK / MAN) as f64 {
        return format!("{}만", num(man as u64));
    }
    if round(amount * 10.0 / EOK as f64, toward) < (10 * JO / EOK) as f64 {
        one_decimal(amount, EOK, "억", toward)
    } else {
        one_decimal(amount, JO, "조", toward)
    }
}

/// Meso written out in full, unit by unit, the zero ones left out: "300억 1790만 3212메소", "3억 메소".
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

/// A count that is an expectation, with one decimal below 100 ("2.4개") and whole above.
pub fn count(value: f64, unit: &str) -> String {
    if (value * 10.0).round() < 1000.0 {
        format!("{value:.1}{unit}")
    } else {
        format!("{}{unit}", num(value.round() as u64))
    }
}

/// A share as a whole percent, as an event or a discount is named: "30%".
pub fn whole_percent(share: f64) -> String {
    format!("{}%", (share * 100.0).round())
}

/// A chance with one decimal: "87.3%".
pub fn percent(chance: f64, toward: Toward) -> String {
    let tenths = round(chance * 1000.0, toward).clamp(0.0, 1000.0) as u64;
    format!("{}.{}%", tenths / 10, tenths % 10)
}

/// A chance on a figure's axis or a quantile's name: a whole percent as it is ("90%"), the
/// rest with one decimal.
pub fn chance(chance: f64) -> String {
    let text = format!("{:.1}", chance * 100.0);
    format!("{}%", text.strip_suffix(".0").unwrap_or(&text))
}

/// An amount of meso the player types, separators allowed: "30,017,903,212". None when it is
/// not a whole nonnegative number.
pub fn parse_meso(text: &str) -> Option<i64> {
    let digits = text.trim().replace(',', "");
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// A meso tick on a figure's axis: in 억 with as many decimals as the step between ticks
/// needs, 조 once the step is a whole 1,000억, 만 while it is under 1,000만.
pub fn meso_tick(value: f64, step: f64) -> String {
    let (unit, name) = if step >= 1000.0 * EOK as f64 {
        (JO as f64, "조")
    } else if step >= 1000.0 * MAN as f64 {
        (EOK as f64, "억")
    } else {
        (MAN as f64, "만")
    };
    let (value, step) = (value / unit, step / unit);
    let decimals = if step >= 1.0 { 0 } else { (-step.log10().floor()) as usize };
    let text = format!("{value:.decimals$}");
    if decimals == 0 {
        let whole: f64 = text.parse().unwrap_or(0.0);
        return format!("{}{name}", num(whole as u64));
    }
    format!("{text}{name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_round_outwards() {
        assert_eq!(percent(0.87349, Toward::Down), "87.3%");
        assert_eq!(percent(0.87301, Toward::Up), "87.4%");
        assert_eq!(percent(0.873, Toward::Up), "87.3%");
        assert_eq!(meso(1_234_000_000.0, Toward::Down), "12.3억");
        assert_eq!(meso(1_231_000_000.0, Toward::Up), "12.4억");
        assert_eq!(meso(96_880_841.0, Toward::Down), "9,688만");
        assert_eq!(meso(2.5 * JO as f64, Toward::Nearest), "2.5조");
        assert_eq!(meso(99_995_000.0, Toward::Nearest), "1.0억");
        assert_eq!(meso(99_999_999.0, Toward::Up), "1.0억");
        assert_eq!(meso(99_999_999.0, Toward::Down), "9,999만");
        assert_eq!(meso(999_996_000_000.0, Toward::Nearest), "1.0조");
        assert_eq!(count(99.96, "번"), "100번");
        assert_eq!(whole_percent(0.3), "30%");
    }

    #[test]
    fn typed_amounts() {
        assert_eq!(parse_meso("350000000"), Some(350_000_000));
        assert_eq!(parse_meso(" 30,017,903,212 "), Some(30_017_903_212));
        assert_eq!(parse_meso("-1"), None);
        assert_eq!(parse_meso("3.5"), None);
        assert_eq!(parse_meso("abc"), None);
        assert_eq!(parse_meso("99999999999999999999"), None);
        assert_eq!(typing("3500000").as_deref(), Some("3,500,000"));
        assert_eq!(typing("3,5000,00").as_deref(), Some("3,500,000"));
        assert_eq!(typing("0012").as_deref(), Some("0,012"));
        assert_eq!(typing("12a"), None);
        assert_eq!(typing(""), None);
        assert_eq!(full_meso(30_017_903_212), "300억 1790만 3212메소");
        assert_eq!(full_meso(300_000_000), "3억 메소");
        assert_eq!(full_meso(0), "0메소");
        assert_eq!(full_meso(1_000_000_050_000), "1조 5만 메소");
    }

    #[test]
    fn ticks() {
        assert_eq!(meso_tick(5.0 * EOK as f64, 5.0 * EOK as f64), "5억");
        assert_eq!(meso_tick(0.5 * EOK as f64, 0.5 * EOK as f64), "0.5억");
        assert_eq!(meso_tick(2.0 * JO as f64, 0.5 * JO as f64), "2.0조");
        assert_eq!(meso_tick(400_000.0, 200_000.0), "40만");
        assert_eq!(count(2.43, "개"), "2.4개");
    }
}
