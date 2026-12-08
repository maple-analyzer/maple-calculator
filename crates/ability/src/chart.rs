//! The disclosure data for one reset type as probabilities, ported from `ability/chart.py`.
//!
//! Option probabilities are the integer weights of `option_weight.csv` over their column
//! totals, exact by construction; `option_probability.csv` supplies the Korean names.
//! `option_value.csv` gives the values an option shows at a grade.

use std::collections::BTreeMap;

use crate::config::{self, EVENT_MULTIPLIER, MESO_VALUE};
use crate::data::{self, field, number};

const ID_COLUMNS: [&str; 2] = ["option_key", "option_ko"];
const LINE_KEY: [&str; 3] = ["reset_type", "ability_grade", "line"];
const COST_KEY: [&str; 3] = ["reset_type", "ability_grade", "locked_count"];
const COST_SUFFIX: &str = "_cost";

#[derive(Debug, Clone)]
pub struct Chart {
    pub reset_type: String,
    /// Low to high, in CSV column order.
    pub grades: Vec<String>,
    pub keys: Vec<String>,
    pub names: Vec<String>,
    /// `option[o][g]`; each grade column sums to 1.
    pub option: Vec<Vec<f64>>,
    /// `value[o][g]`: (value, probability) low value first, equal values merged; empty
    /// where the option cannot roll at that grade.
    pub value: Vec<Vec<Vec<(i64, f64)>>>,
    /// Line -> probability per grade.
    pub line_grade: BTreeMap<usize, Vec<f64>>,
    /// (currency, price per locked-line count), currencies in CSV column order.
    pub cost: Vec<(String, Vec<f64>)>,
}

/// Every grade column of the option charts, in order.
fn grade_columns(header: &[String]) -> Vec<String> {
    header.iter().filter(|c| !ID_COLUMNS.contains(&c.as_str())).cloned().collect()
}

/// `option_value.csv` as P(value | option, grade), equal values merged. An option's tiers
/// must sum to 100, give a value exactly where the option chart has a weight, and at a
/// higher grade lie above every value of a lower one, so a value names its grade.
fn option_values(keys: &[String], grades: &[String], option: &[Vec<f64>]) -> Vec<Vec<Vec<(i64, f64)>>> {
    let (_, rows) = data::read("option_value.csv");
    keys.iter()
        .zip(option)
        .map(|(key, weights)| {
            let tiers: Vec<_> = rows.iter().filter(|r| field(r, "option_key") == key).collect();
            let total: f64 = tiers.iter().map(|r| number(r, "probability")).sum();
            assert!((total - 100.0).abs() < 1e-9, "option_value.csv: {key} tiers sum to {total}, not 100");
            let mut below: Option<i64> = None;
            grades
                .iter()
                .zip(weights)
                .map(|(grade, weight)| {
                    let mut merged: BTreeMap<i64, f64> = BTreeMap::new();
                    let filled: Vec<_> = tiers.iter().filter(|r| !field(r, grade).trim().is_empty()).collect();
                    for row in &filled {
                        let value = field(row, grade).trim().parse().expect("an integer value");
                        *merged.entry(value).or_default() += number(row, "probability");
                    }
                    assert!(
                        filled.is_empty() == (*weight == 0.0) && (filled.is_empty() || filled.len() == tiers.len()),
                        "option_value.csv: {key} at {grade} does not match the option chart"
                    );
                    if let (Some(low), Some(under)) = (merged.keys().next(), below) {
                        assert!(*low > under, "option_value.csv: {key} at {grade} overlaps a lower grade's values");
                    }
                    below = merged.keys().next_back().copied().or(below);
                    merged.into_iter().map(|(v, p)| (v, p / 100.0)).collect()
                })
                .collect()
        })
        .collect()
}

impl Chart {
    pub fn load(ability_grade: &str, reset_type: &str) -> Self {
        let (prob_header, prob_rows) = data::read("option_probability.csv");
        let grades = grade_columns(&prob_header);
        let (_, weight_rows) = data::read("option_weight.csv");
        let keys: Vec<String> = weight_rows.iter().map(|r| field(r, "option_key").to_string()).collect();
        let prob_keys: Vec<&str> = prob_rows.iter().map(|r| field(r, "option_key")).collect();
        assert_eq!(keys, prob_keys, "option_weight.csv and option_probability.csv disagree on rows");
        let names = prob_rows.iter().map(|r| field(r, "option_ko").to_string()).collect();

        let weights: Vec<Vec<f64>> =
            weight_rows.iter().map(|r| grades.iter().map(|g| number(r, g)).collect()).collect();
        let totals: Vec<f64> = (0..grades.len()).map(|g| weights.iter().map(|w| w[g]).sum()).collect();
        let option: Vec<Vec<f64>> =
            weights.iter().map(|w| w.iter().zip(&totals).map(|(w, t)| w / t).collect()).collect();

        let value = option_values(&keys, &grades, &option);

        let (line_header, line_rows) = data::read("line_grade_probability.csv");
        let line_grades: Vec<String> =
            line_header.iter().filter(|c| !LINE_KEY.contains(&c.as_str())).cloned().collect();
        assert_eq!(line_grades, grades, "grade columns differ between the option and line-grade charts");
        let mut line_grade = BTreeMap::new();
        for row in &line_rows {
            if field(row, "reset_type") != reset_type || field(row, "ability_grade") != ability_grade {
                continue;
            }
            let line: usize = field(row, "line").parse().expect("line");
            let probs: Vec<f64> = grades.iter().map(|g| number(row, g) / 100.0).collect();
            assert!((probs.iter().sum::<f64>() - 1.0).abs() < 1e-9, "line {line} grade probabilities do not sum to 1");
            assert!(line_grade.insert(line, probs).is_none(), "duplicate line-grade row for line {line}");
        }
        assert!(!line_grade.is_empty(), "no line_grade_probability rows for {reset_type:?}, {ability_grade:?}");

        let (cost_header, cost_rows) = data::read("reset_cost.csv");
        let mut by_count: Vec<_> = cost_rows
            .iter()
            .filter(|r| field(r, "reset_type") == reset_type && field(r, "ability_grade") == ability_grade)
            .collect();
        assert!(!by_count.is_empty(), "no reset_cost rows for {reset_type:?}, {ability_grade:?}");
        by_count.sort_by_key(|r| field(r, "locked_count").parse::<usize>().expect("locked_count"));
        for (i, row) in by_count.iter().enumerate() {
            assert_eq!(field(row, "locked_count").parse::<usize>().ok(), Some(i), "locked counts must run 0, 1, ...");
        }
        let mut cost = Vec::new();
        for column in cost_header.iter().filter(|c| !COST_KEY.contains(&c.as_str())) {
            let currency = column.strip_suffix(COST_SUFFIX).unwrap_or_else(|| panic!("unexpected column {column:?}"));
            let blank = by_count.iter().filter(|r| field(r, column).trim().is_empty()).count();
            if blank == by_count.len() {
                continue; // this reset type does not charge this currency
            }
            assert_eq!(blank, 0, "{column} is priced for only some lock counts of {reset_type:?}");
            cost.push((currency.to_string(), by_count.iter().map(|r| number(r, column)).collect()));
        }

        Self { reset_type: reset_type.to_string(), grades, keys, names, option, value, line_grade, cost }
    }

    fn value_sums(&self, option: usize, floor: Option<i64>, power: i32) -> Vec<f64> {
        let counts = |v: i64| floor.is_none_or(|f| v >= f);
        self.value[option]
            .iter()
            .map(|row| row.iter().filter(|(v, _)| counts(*v)).map(|(_, p)| p.powi(power)).sum())
            .collect()
    }

    /// Per grade, P(the option's value is at least `floor`); `None` asks nothing.
    pub fn share(&self, option: usize, floor: Option<i64>) -> Vec<f64> {
        self.value_sums(option, floor, 1)
    }

    /// Per grade, P(two draws of the option show the same value, at least `floor`).
    pub fn share_repeat(&self, option: usize, floor: Option<i64>) -> Vec<f64> {
        self.value_sums(option, floor, 2)
    }

    pub fn lines(&self) -> Vec<usize> {
        self.line_grade.keys().copied().collect()
    }

    /// Per grade, the option mass left once the `excluded` options cannot be drawn.
    pub fn remaining(&self, excluded: &[usize]) -> Vec<f64> {
        (0..self.grades.len()).map(|g| 1.0 - excluded.iter().map(|&e| self.option[e][g]).sum::<f64>()).collect()
    }

    pub fn grade_index(&self, grade: &str) -> usize {
        self.grades.iter().position(|g| g == grade).unwrap_or_else(|| panic!("unknown grade {grade:?}"))
    }

    pub fn index_of(&self, key: &str) -> usize {
        self.keys.iter().position(|k| k == key).unwrap_or_else(|| panic!("unknown option_key {key:?}"))
    }

    pub fn currencies(&self) -> Vec<&str> {
        self.cost.iter().map(|(c, _)| c.as_str()).collect()
    }

    /// Price per reset by locked-line count, per currency (in `cost` order), at list price or
    /// during the 반값 이벤트.
    pub fn prices(&self, event: bool) -> Vec<Vec<f64>> {
        let factor: Vec<f64> = self
            .cost
            .iter()
            .map(|(currency, _)| {
                if !event {
                    return 1.0;
                }
                EVENT_MULTIPLIER
                    .iter()
                    .find(|(r, c, _)| *r == self.reset_type && c == currency)
                    .map(|(_, _, m)| *m)
                    .unwrap_or_else(|| panic!("no 반값 이벤트 multiplier for {}, {currency}", self.reset_type))
            })
            .collect();
        let counts = self.cost[0].1.len();
        (0..counts).map(|k| self.cost.iter().zip(&factor).map(|((_, p), f)| p[k] * f).collect()).collect()
    }

    /// Meso value of one unit of each currency, in `cost` order: `rates` where given, else
    /// `MESO_VALUE`.
    pub fn meso_values(&self, rates: &[(&str, f64)]) -> Vec<f64> {
        self.cost
            .iter()
            .map(|(c, _)| {
                rates.iter().find(|(r, _)| r == c).map_or_else(|| config::lookup(&MESO_VALUE, c), |(_, v)| *v)
            })
            .collect()
    }

    /// The currency every value is ranked in (meso value 1).
    pub fn base_currency() -> &'static str {
        MESO_VALUE.iter().find(|(_, v)| *v == 1.0).map(|(c, _)| *c).expect("a base currency")
    }
}
