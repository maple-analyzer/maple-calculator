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
