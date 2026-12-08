//! How numbers are written for the player, as plain text. The TUI and the website both show
//! these strings, so a rounding rule lives here once. No colours, no layout.

use crate::report::Chance;
pub const MAN: u128 = 10_000;
pub const EOK: u128 = 100_000_000;
pub const JO: u128 = 1_000_000_000_000;

/// Whole number with thousands separators, e.g. 216811 -> "216,811".
pub fn num(value: u128) -> String {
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

/// Percent with three significant digits below 1% ("0.844%", "0.00211%"), two decimals above.
pub fn percent(chance: Chance) -> String {
    let value = chance.probability() * 100.0;
    if chance.numerator == 0 {
        return "0%".to_string();
    }
    let decimals = if value >= 1.0 { 2 } else { 2 + (-value.log10().floor()) as usize };
    format!("{value:.decimals$}%")
}

/// `amount` in `unit`s, rounded to one decimal: "10.2억".
pub fn one_decimal(amount: u128, unit: u128, name: &str) -> String {
    let tenths = (amount * 10 + unit / 2) / unit;
    format!("{}.{}{name}", num(tenths / 10), tenths % 10)
}

/// Meso in the largest of 조 / 억 with one decimal, or whole 만 below 1억.
pub fn meso(amount: u128) -> String {
    if amount >= JO {
        one_decimal(amount, JO, "조")
    } else if amount >= EOK {
        one_decimal(amount, EOK, "억")
    } else {
        format!("{}만", num((amount + MAN / 2) / MAN))
    }
}

/// Meso always in 억 with one decimal, so a column of them lines up on the decimal point.
pub fn meso_eok(amount: u128) -> String {
    one_decimal(amount, EOK, "억")
}

/// A chance on a figure's axis: a whole percent as it is ("90%"), the rest with one decimal
/// ("84.4%").
pub fn chance(chance: f64) -> String {
    let text = format!("{:.1}", chance * 100.0);
    format!("{}%", text.strip_suffix(".0").unwrap_or(&text))
}

/// A tick on a figure's axis whose ticks are `step` apart: whole numbers with thousands
/// separators, and as many decimals as the step needs below 1.
pub fn tick(value: f64, step: f64) -> String {
    if step >= 1.0 {
        return num(value.round() as u128);
    }
    let decimals = (-step.log10().floor()) as usize;
    format!("{value:.decimals$}")
}
