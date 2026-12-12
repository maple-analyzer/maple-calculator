//! Decimal numbers as integers: weights, targets and scores in thousandths.
//!
//! Scores are compared with `>=`, so they must be exact; `0.03` has no exact `f64`.

use std::fmt;

/// Decimal places kept. Input with more is rejected.
pub const DECIMALS: usize = 3;
const SCALE: i64 = 10_i64.pow(DECIMALS as u32);
/// Largest whole part accepted. Far above any real weight or target, and small enough that
/// a score (weights * value per tier * tier, over 4 options) stays well inside `i64`.
pub const MAX_WHOLE: i64 = 1_000_000;

/// A non-negative decimal, stored as thousandths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Milli(pub i64);

impl Milli {
    pub const ZERO: Milli = Milli(0);

    /// A whole number, e.g. `Milli::whole(10)` is 10.
    pub const fn whole(units: i64) -> Milli {
        Milli(units * SCALE)
    }

    /// Parse text such as "120", "0.03", "1." or " 1,000.5 ": surrounding blanks and
    /// separators are dropped. None when the rest is not a plain decimal with a whole part and
    /// at most `DECIMALS` places, or is above `MAX_WHOLE`.
    pub fn parse(text: &str) -> Option<Milli> {
        let text = text.trim().replace(',', "");
        let (whole, frac) = text.split_once('.').unwrap_or((&text, ""));
        let all_digits = |part: &str| part.chars().all(|ch| ch.is_ascii_digit());
        if whole.is_empty() || !all_digits(whole) || !all_digits(frac) || frac.len() > DECIMALS {
            return None;
        }
        let whole: i64 = whole.parse().ok()?;
        let frac: i64 = format!("{frac:0<DECIMALS$}").parse().ok()?;
        let units = whole.checked_mul(SCALE)?.checked_add(frac)?;
        (units <= MAX_WHOLE * SCALE).then_some(Milli(units))
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// For drawing only: a score is never compared as a float.
    pub fn as_f64(self) -> f64 {
        self.0 as f64 / SCALE as f64
    }
}

/// Shortest decimal text: `Milli(12000)` is "12", `Milli(30)` is "0.03".
impl fmt::Display for Milli {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let (whole, frac) = (self.0.abs() / SCALE, self.0.abs() % SCALE);
        if frac == 0 {
            return write!(f, "{sign}{whole}");
        }
        let digits = format!("{frac:0DECIMALS$}");
        write!(f, "{sign}{whole}.{}", digits.trim_end_matches('0'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_prints_round_trip() {
        for (text, units) in [("120", 120_000), ("0.03", 30), ("1.5", 1_500), ("0", 0), ("7.125", 7_125)] {
            assert_eq!(Milli::parse(text), Some(Milli(units)));
            assert_eq!(Milli(units).to_string(), text);
        }
        assert_eq!(Milli::parse("1."), Some(Milli(1_000)));
        assert_eq!(Milli::parse("1000000"), Some(Milli(1_000_000_000)));
        assert_eq!(Milli::parse(" 1,000.5 "), Some(Milli(1_000_500)));
    }

    #[test]
    fn rejects_what_is_not_a_short_decimal() {
        for text in ["", ".5", "1.2345", "-1", "1e3", "1.2.3", "abc", "1000000.001", "9000000000000000"] {
            assert_eq!(Milli::parse(text), None, "{text:?}");
        }
    }
}
