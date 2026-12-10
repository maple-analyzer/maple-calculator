//! Game numbers from data/*.csv, embedded into the binary. Nothing in the code restates them.
//!
//! The CSVs are simple (no quotes, no embedded commas), so they are split by hand.

use crate::ratio::Ratio;

/// One CSV row as (column header, cell) pairs, in file order.
type Row = Vec<(&'static str, &'static str)>;

fn read_rows(text: &'static str) -> Vec<Row> {
    let mut lines = text.lines().filter(|line| !line.trim().is_empty());
    let header: Vec<&'static str> = lines.next().unwrap_or_default().split(',').collect();
    lines.map(|line| header.iter().copied().zip(line.split(',')).collect()).collect()
}

fn field(row: &Row, key: &str) -> &'static str {
    row.iter()
        .find(|(header, _)| *header == key)
        .map(|(_, cell)| cell.trim())
        .unwrap_or_else(|| panic!("CSV row has no column {key:?}"))
}

fn int<T: std::str::FromStr>(text: &str) -> T {
    text.parse().unwrap_or_else(|_| panic!("not an integer: {text:?}"))
}

/// How an attempt's cost grows with the star.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Exponent {
    /// `base + level^3 * (star + 1) / divisor`, exact.
    Linear,
    /// `base + level^3 * (star + 1)^e / divisor`, in `f64`.
    Power(f64),
}

#[derive(Debug, Clone)]
pub struct AttemptRow {
    pub success: Ratio,
    /// Destroy chance = (1 - success) * ratio.
    pub destroy_ratio: Ratio,
    /// The 100% success event covers this star.
    pub sure_event: bool,
    pub exponent: Exponent,
    pub divisor: i64,
}

#[derive(Debug, Clone)]
pub struct Tables {
    rules: Vec<(&'static str, Ratio)>,
    /// Indexed by star.
    pub attempts: Vec<AttemptRow>,
    /// (level, max star).
    pub max_star: Vec<(u32, usize)>,
    /// (star, level, meso).
    recovery: Vec<(usize, u32, i64)>,
    /// (star, spare items).
    recovery_items: Vec<(usize, u32)>,
}

impl Tables {
    pub fn load() -> Tables {
        let rules = read_rows(include_str!("../data/rules.csv"))
            .iter()
            .map(|r| (field(r, "key"), Ratio::parse(field(r, "value"))))
            .collect();
        let mut attempts = Vec::new();
        for (i, r) in read_rows(include_str!("../data/attempt.csv")).iter().enumerate() {
            assert_eq!(int::<usize>(field(r, "star")), i, "attempt.csv must list stars 0, 1, 2, ... in order");
            let exponent = match field(r, "cost_exponent") {
                "1" => Exponent::Linear,
                e => Exponent::Power(e.parse().expect("cost_exponent")),
            };
            attempts.push(AttemptRow {
                success: Ratio::parse(field(r, "success_pct")) * Ratio::new(1, 100),
                destroy_ratio: Ratio::parse(field(r, "destroy_ratio")),
                sure_event: field(r, "sure_event") == "1",
                exponent,
                divisor: int(field(r, "cost_divisor")),
            });
        }
        let max_star: Vec<(u32, usize)> = read_rows(include_str!("../data/max_star.csv"))
            .iter()
            .map(|r| (int(field(r, "level")), int(field(r, "max_star"))))
            .collect();
        let mut recovery = Vec::new();
        let mut recovery_items = Vec::new();
        for r in read_rows(include_str!("../data/recovery.csv")) {
            let star = int(field(&r, "star"));
            recovery_items.push((star, int(field(&r, "spare_items"))));
            for &(level, _) in &max_star {
                let cell = field(&r, &level.to_string());
                if !cell.is_empty() {
                    recovery.push((star, level, int(cell)));
                }
            }
        }
        Tables { rules, attempts, max_star, recovery, recovery_items }
    }

    pub fn rule(&self, key: &str) -> Ratio {
        self.rules.iter().find(|(k, _)| *k == key).map(|(_, v)| *v).unwrap_or_else(|| panic!("no rule {key:?}"))
    }

    pub fn rule_int(&self, key: &str) -> i64 {
        self.rule(key).to_int() as i64
    }

    pub fn rule_star(&self, key: &str) -> usize {
        self.rule_int(key) as usize
    }

    pub fn max_star(&self, level: u32) -> Option<usize> {
        self.max_star.iter().find(|(l, _)| *l == level).map(|(_, m)| *m)
    }

    /// The highest star any item reaches.
    pub fn highest_star(&self) -> usize {
        self.max_star.iter().map(|&(_, top)| top).max().expect("a level")
    }

    /// The first star an attempt can destroy at.
    pub fn first_destroyable(&self) -> usize {
        self.attempts.iter().position(|row| !row.destroy_ratio.is_zero()).expect("a destroyable star")
    }

    /// The stars destroy protection is offered at.
    pub fn protect_stars(&self) -> std::ops::RangeInclusive<usize> {
        self.rule_star("protect_min_star")..=self.rule_star("protect_max_star")
    }

    /// Recovery meso and spare items for an item recovered to `star`, if the table has it.
    pub fn recovery(&self, star: usize, level: u32) -> Option<(i64, u32)> {
        let meso = self.recovery.iter().find(|(s, l, _)| *s == star && *l == level)?.2;
        let items = self.recovery_items.iter().find(|(s, _)| *s == star)?.1;
        Some((meso, items))
    }

    /// Undiscounted attempt cost: the formula floored to a multiple of `cost_floor`.
    pub fn base_cost(&self, level: u32, star: usize) -> i64 {
        let row = &self.attempts[star];
        let base = self.rule_int("cost_base");
        let floor = self.rule_int("cost_floor");
        let cube = i64::from(level).pow(3);
        match row.exponent {
            Exponent::Linear => {
                let raw =
                    Ratio::int(base.into()) + Ratio::new(i128::from(cube) * (star as i128 + 1), row.divisor.into());
                (raw * Ratio::new(1, floor.into())).floor() as i64 * floor
            }
            Exponent::Power(e) => {
                let raw = base as f64 + cube as f64 * ((star + 1) as f64).powf(e) / row.divisor as f64;
                (raw / floor as f64).floor() as i64 * floor
            }
        }
    }
}
