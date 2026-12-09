//! Exact fractions for the game data: rates and discounts are short decimals, so every
//! product the model takes of them fits an `i128` with room to spare.

use std::cmp::Ordering;
use std::ops::{Add, Mul, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ratio {
    num: i128,
    den: i128,
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.abs()
}

impl Ratio {
    pub const ZERO: Ratio = Ratio { num: 0, den: 1 };
    pub const ONE: Ratio = Ratio { num: 1, den: 1 };

    pub fn new(num: i128, den: i128) -> Ratio {
        assert!(den != 0, "zero denominator");
        let g = gcd(num, den).max(1) * den.signum();
        Ratio { num: num / g, den: den / g }
    }

    pub fn int(value: i128) -> Ratio {
        Ratio { num: value, den: 1 }
    }

    /// A plain decimal such as `99.75`, `0.03` or `12`.
    pub fn parse(text: &str) -> Ratio {
        let text = text.trim();
        let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
        let digits = format!("{whole}{frac}");
        let num: i128 = digits.parse().unwrap_or_else(|_| panic!("not a decimal: {text:?}"));
        Ratio::new(num, 10i128.pow(frac.len() as u32))
    }

    pub fn is_zero(self) -> bool {
        self.num == 0
    }

    pub fn floor(self) -> i128 {
        self.num.div_euclid(self.den)
    }

    pub fn ceil(self) -> i128 {
        -(-self.num).div_euclid(self.den)
    }

    /// The integer value; panics on a fraction.
    pub fn to_int(self) -> i128 {
        assert!(self.den == 1, "{}/{} is not an integer", self.num, self.den);
        self.num
    }

    /// Correctly rounded: both parts are exact in `f64` for the game's small decimals.
    pub fn to_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }
}

impl Add for Ratio {
    type Output = Ratio;
    fn add(self, other: Ratio) -> Ratio {
        Ratio::new(self.num * other.den + other.num * self.den, self.den * other.den)
    }
}

impl Sub for Ratio {
    type Output = Ratio;
    fn sub(self, other: Ratio) -> Ratio {
        Ratio::new(self.num * other.den - other.num * self.den, self.den * other.den)
    }
}

impl Mul for Ratio {
    type Output = Ratio;
    fn mul(self, other: Ratio) -> Ratio {
        Ratio::new(self.num * other.num, self.den * other.den)
    }
}

impl PartialOrd for Ratio {
    fn partial_cmp(&self, other: &Ratio) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Ratio {
    fn cmp(&self, other: &Ratio) -> Ordering {
        (self.num * other.den).cmp(&(other.num * self.den))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_round() {
        assert_eq!(Ratio::parse("99.75"), Ratio::new(399, 4));
        assert_eq!(Ratio::parse("0.03") * Ratio::int(100), Ratio::int(3));
        assert_eq!(Ratio::new(7, 2).floor(), 3);
        assert_eq!(Ratio::new(7, 2).ceil(), 4);
        assert_eq!(Ratio::new(-7, 2).floor(), -4);
        assert!(Ratio::parse("0.1") < Ratio::parse("0.15"));
    }
}
