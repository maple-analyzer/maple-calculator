//! Item settings -> solver Params. No display code here.

use crate::chaos::{ChaosParams, round_chance};
use crate::data;
use crate::solver::Params;

/// The two ways of scrolling this calculator works out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// 주흔작: scrolls bought with 주문의 흔적, every slot to succeed.
    Trace,
    /// 놀긍작: 놀라운 긍정의 혼돈 주문서, toward a score.
    Chaos,
}

impl Method {
    pub const ALL: [Method; 2] = [Method::Trace, Method::Chaos];

    pub fn key(self) -> &'static str {
        match self {
            Method::Trace => "trace",
            Method::Chaos => "chaos",
        }
    }

    pub fn from_key(key: &str) -> Option<Method> {
        Method::ALL.into_iter().find(|method| method.key() == key)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItemConfig {
    pub part: &'static str, // a row of parts.csv
    pub level: u32,
    pub kind: &'static str, // a scroll column label of prob.csv, e.g. "30%"
    pub fever: bool,
    pub half: bool, // half-price event: every trace cost, regular and special, is halved
    pub ark: bool,
    pub bonus: u32, // percentage points added to the success rate
    pub free_whites: usize,
    pub free_innocents: usize,
}

/// Most free whites (and, separately, free innocents) the TUI accepts. The solver builds
/// (whites + 1) * (innocents + 1) levels, so this bounds its work.
pub const MAX_FREE_ITEMS: usize = 50;

pub fn kind_labels() -> Vec<&'static str> {
    data::success_rates(false).into_iter().map(|(label, _)| label).collect()
}

/// Traces one white or innocent (`key` of special_scrolls.csv) takes, the half-price event
/// rounded against the player, i.e. up.
fn special_traces(key: &str, half: bool) -> f64 {
    halved(data::special_cost(key), half)
}

fn halved(full: f64, half: bool) -> f64 {
    if half { (full / 2.0).ceil() } else { full }
}

fn innocent_key(ark: bool) -> &'static str {
    if ark { "ark_innocent" } else { "innocent" }
}

pub fn build_params(config: &ItemConfig) -> Params {
    let part = data::load_part(config.part);
    let costs = data::scroll_costs(&part, config.level);
    let rates = data::success_rates(config.fever);
    let max_bonus = data::bonus_cap_total();
    assert!(config.bonus <= max_bonus, "bonus {}%p is outside 0..{max_bonus}", config.bonus);
    for count in [config.free_whites, config.free_innocents] {
        assert!(count <= MAX_FREE_ITEMS, "{count} free items is over the cap {MAX_FREE_ITEMS}");
    }

    Params {
        n_slots: part.n_slots,
        success_rate: (data::lookup(&rates, config.kind) + config.bonus as f64 / 100.0).min(1.0),
        scroll_cost: halved(data::lookup(&costs, config.kind), config.half),
        white_cost: special_traces("white", config.half),
        innocent_cost: special_traces(innocent_key(config.ark), config.half),
        free_whites: config.free_whites,
        free_innocents: config.free_innocents,
    }
}

// --- 놀긍작 ----------------------------------------------------------------------------------

/// The stats a 놀긍 success raises that the score counts, in the order they are asked. Max HP
/// is left out for now (user decision, 2026-12-12).
pub const CHAOS_STATS: [&str; 6] = ["str", "dex", "int", "luk", "attack", "magic"];

/// Most free whites (and, separately, free innocents) for 놀긍작: every pair of counts is a
/// level as large as the whole state space, so this bounds the work (docs/chaos.md).
pub const MAX_CHAOS_FREE_ITEMS: usize = 5;

/// Most score units a target may take (docs/chaos.md#score). Finer weights make more units.
pub const MAX_TARGET_UNITS: usize = 2000;

/// A target that `n` successes reach with a smaller chance than this is refused.
pub const MIN_ROUND_CHANCE: f64 = 1e-7;

#[derive(Debug, Clone, PartialEq)]
pub struct ChaosConfig {
    pub part: &'static str, // a row of parts.csv whose 놀긍작 is O
    pub half: bool,         // the half-price event: whites and innocents take half the traces
    pub ark: bool,
    /// The 놀긍's success chance in thousandths of a percent (60% is 60_000), as typed.
    pub rate: i64,
    /// Meso per 놀긍, as typed.
    pub price: u64,
    /// Meso per 주문의 흔적, what whites and innocents are bought with.
    pub trace_price: u64,
    pub free_whites: usize,
    pub free_innocents: usize,
    /// Thousandths of score per point of each stat, in `CHAOS_STATS` order.
    pub weights: [i64; CHAOS_STATS.len()],
    /// Thousandths of score.
    pub target: i64,
}

/// Why a 놀긍작 goal is not worked out.
#[derive(Debug, Clone, PartialEq)]
pub enum ChaosError {
    /// The success chance is 0% or over 100%.
    BadRate,
    NoWeight,
    NoTarget,
    /// Even every success gaining the most falls short; `best` is that score in thousandths.
    Unreachable {
        best: i64,
    },
    /// The weights split the target into more units than `MAX_TARGET_UNITS`.
    TooFine,
    /// A full run reaches the target with a chance under `MIN_ROUND_CHANCE`.
    TooUnlikely,
}

/// What a 놀긍작 config is worked out as.
#[derive(Debug, Clone, PartialEq)]
pub struct ChaosGoal {
    pub params: ChaosParams,
    /// Thousandths of score per unit.
    pub unit: i64,
    /// Traces per white and per innocent.
    pub white_traces: f64,
    pub innocent_traces: f64,
    /// The chance that a run with every slot succeeding reaches the target.
    pub round_chance: f64,
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The gain of one success in units: the weighted draws of every counted stat, added up.
/// A gain at or past `target` reaches it whatever came before, so it is kept in the last cell,
/// `target`: the run ends there all the same, and the vector stays as short as the goal.
fn gain_distribution(draws: &[(usize, f64)], weights: &[i64], unit: i64, target: usize) -> Vec<f64> {
    let mut gain = vec![1.0];
    for &weight in weights.iter().filter(|weight| **weight > 0) {
        let step = (weight / unit) as usize;
        let top = draws.iter().map(|(amount, _)| amount * step).max().unwrap_or(0);
        let mut next = vec![0.0; (gain.len() + top).min(target + 1)];
        for (score, &chance) in gain.iter().enumerate() {
            for &(amount, draw) in draws {
                next[(score + amount * step).min(target)] += chance * draw;
            }
        }
        gain = next;
    }
    gain
}

pub fn build_chaos(config: &ChaosConfig) -> Result<ChaosGoal, ChaosError> {
    let part = data::load_part(config.part);
    assert!(part.chaos, "{} is not worked out for 놀긍작", config.part);
    for count in [config.free_whites, config.free_innocents] {
        assert!(count <= MAX_CHAOS_FREE_ITEMS, "{count} free items is over the cap {MAX_CHAOS_FREE_ITEMS}");
    }
    if config.rate <= 0 || config.rate > FULL_RATE {
        return Err(ChaosError::BadRate);
    }
    let unit = config.weights.iter().fold(0, |acc, &weight| gcd(weight, acc));
    if unit == 0 {
        return Err(ChaosError::NoWeight);
    }
    if config.target <= 0 {
        return Err(ChaosError::NoTarget);
    }
    let draws = data::chaos_gains();
    let top_draw = draws.iter().map(|(amount, _)| *amount).max().unwrap_or(0) as i64;
    // Every counted stat at its top draw on every slot.
    let best = part.n_slots as i64 * top_draw * config.weights.iter().filter(|weight| **weight > 0).sum::<i64>();
    if best < config.target {
        return Err(ChaosError::Unreachable { best });
    }
    let target = ((config.target + unit - 1) / unit) as usize;
    if target > MAX_TARGET_UNITS {
        return Err(ChaosError::TooFine);
    }
    let gain = gain_distribution(&draws, &config.weights, unit, target);
    let chance = round_chance(&gain, part.n_slots, target);
    if chance < MIN_ROUND_CHANCE {
        return Err(ChaosError::TooUnlikely);
    }
    let white_traces = special_traces("white", config.half);
    let innocent_traces = special_traces(innocent_key(config.ark), config.half);
    let trace_price = config.trace_price as f64;
    Ok(ChaosGoal {
        params: ChaosParams {
            n_slots: part.n_slots,
            success_rate: config.rate as f64 / FULL_RATE as f64,
            gain,
            target,
            scroll_cost: config.price as f64,
            white_cost: white_traces * trace_price,
            innocent_cost: innocent_traces * trace_price,
            free_whites: config.free_whites,
            free_innocents: config.free_innocents,
        },
        unit,
        white_traces,
        innocent_traces,
        round_chance: chance,
    })
}

/// 100% in the thousandths of a percent `ChaosConfig::rate` is kept in (`format::parse_decimal`).
pub const FULL_RATE: i64 = 100 * crate::format::THOUSANDTHS;

/// The 놀긍 of chaos.csv as the form starts with it: (success chance in thousandths of a
/// percent, meso per scroll).
pub fn default_chaos_scroll() -> (i64, u64) {
    let (rate, price) = data::chaos_scroll();
    ((rate * FULL_RATE as f64).round() as i64, price as u64)
}

/// Score in thousandths -> whole units, rounded down: a score between two units has not
/// reached the higher one.
pub fn score_units(score: i64, unit: i64) -> usize {
    (score.max(0) / unit) as usize
}

/// The weights the form starts with, in thousandths: STR as the main stat and attack at 3, as
/// 추가옵션's form starts.
const DEFAULT_CHAOS_WEIGHTS: [(&str, i64); 2] = [("str", 1000), ("attack", 3000)];

pub fn default_chaos_weight(stat: &str) -> i64 {
    DEFAULT_CHAOS_WEIGHTS.iter().find(|(key, _)| *key == stat).map_or(0, |(_, weight)| *weight)
}
