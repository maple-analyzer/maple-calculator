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

/// `amount` in `unit`s with one decimal: "10.2억".
fn one_decimal(amount: f64, unit: i64, name: &str, toward: Toward) -> String {
    let tenths = round(amount * 10.0 / unit as f64, toward).max(0.0) as u64;
    format!("{}.{}{name}", num(tenths / 10), tenths % 10)
}

/// Meso in the largest of 조 / 억 with one decimal, or whole 만 below 1억.
pub fn meso(amount: f64, toward: Toward) -> String {
    if amount >= JO as f64 {
        one_decimal(amount, JO, "조", toward)
    } else if amount >= EOK as f64 {
        one_decimal(amount, EOK, "억", toward)
    } else {
        format!("{}만", num(round(amount / MAN as f64, toward).max(0.0) as u64))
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
    if value < 100.0 { format!("{value:.1}{unit}") } else { format!("{}{unit}", num(value.round() as u64)) }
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

/// An amount the player types in 억, back in meso: "3.5" -> 350,000,000. None when it is not
/// a nonnegative number.
pub fn parse_eok(text: &str) -> Option<i64> {
    let value: f64 = text.trim().replace(',', "").parse().ok()?;
    (value.is_finite() && value >= 0.0 && value * (EOK as f64) < i64::MAX as f64)
        .then(|| (value * EOK as f64).round() as i64)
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
    }

    #[test]
    fn typed_amounts() {
        assert_eq!(parse_eok("3.5"), Some(350_000_000));
        assert_eq!(parse_eok(" 1,200 "), Some(120_000_000_000));
        assert_eq!(parse_eok("-1"), None);
        assert_eq!(parse_eok("abc"), None);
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
