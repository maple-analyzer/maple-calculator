//! One solved goal and the questions the TUI asks of it: which options and grades can be
//! targets, what the next reset can show, and every lock choice ranked. Computes nothing
//! new; formats nothing.

use std::collections::{BTreeMap, HashMap};

use crate::chart::Chart;
use crate::config::{ABILITY_GRADE, MESO_VALUE, TARGET_GRADES, TARGET_OPTIONS, per_target_reset_type};
use crate::strategy::{self, Hit, Problem, Solution, State};

/// What the player set up: target options, each one's grade, and the event.
#[derive(Debug, Clone, PartialEq)]
pub struct Goal {
    pub targets: Vec<usize>,
    pub grades: Vec<&'static str>,
    /// Each target's lowest wanted value, `None` for any value of its grade.
    pub floors: Vec<Option<i64>>,
    pub event: bool,
    /// Meso value of one unit of a currency, where the player changed it from `MESO_VALUE`.
    pub rates: Vec<(&'static str, f64)>,
}

impl Goal {
    /// The reset type the goal is rolled with: the hardcoded per-target rule.
    pub fn reset_type(&self) -> &'static str {
        per_target_reset_type(self.grades.iter().filter(|m| **m == TARGET_GRADES[0]).count())
    }

    /// Targets in display order: top grade first (`TARGET_GRADES` order), then by name. The
    /// value does not depend on target order; this only makes 유/레/유 read 레/유/유.
    pub fn ordered(mut self, chart: &Chart) -> Self {
        let rank = |g: &str| TARGET_GRADES.iter().position(|t| *t == g).unwrap_or(TARGET_GRADES.len());
        let mut rows: Vec<(usize, &'static str, Option<i64>)> =
            (0..self.targets.len()).map(|t| (self.targets[t], self.grades[t], self.floors[t])).collect();
        rows.sort_by(|a, b| rank(a.1).cmp(&rank(b.1)).then_with(|| chart.names[a.0].cmp(&chart.names[b.0])));
        self.targets = rows.iter().map(|r| r.0).collect();
        self.grades = rows.iter().map(|r| r.1).collect();
        self.floors = rows.iter().map(|r| r.2).collect();
        self
    }
}

/// The option chart, which every reset type shares; for listing targets before the reset
/// type is known.
pub fn option_chart() -> Chart {
    Chart::load(ABILITY_GRADE, per_target_reset_type(0))
}

/// The values `option` shows at `grade`, lowest first: what a target's floor can be.
pub fn floor_choices(chart: &Chart, option: usize, grade: &str) -> Vec<i64> {
    chart.value[option][chart.grade_index(grade)].iter().map(|(value, _)| *value).collect()
}

/// The grades `option` can be asked for: those it can roll at all.
pub fn grade_choices(chart: &Chart, option: usize) -> Vec<&'static str> {
    TARGET_GRADES.into_iter().filter(|g| chart.option[option][chart.grade_index(g)] > 0.0).collect()
}

/// Options offered as targets: `TARGET_OPTIONS` that have a grade choice, in that order.
pub fn target_choices(chart: &Chart) -> Vec<usize> {
    TARGET_OPTIONS.iter().map(|k| chart.index_of(k)).filter(|&o| !grade_choices(chart, o).is_empty()).collect()
}

/// When a reset type charges several currencies, the ones besides the base whose exchange
/// rate decides the ranking, each with its default meso value; empty otherwise.
pub fn rate_currencies(reset_type: &str) -> Vec<(&'static str, f64)> {
    let chart = Chart::load(ABILITY_GRADE, reset_type);
    if chart.currencies().len() < 2 {
        return Vec::new(); // one currency: nothing to weigh against another
    }
    let base = Chart::base_currency();
    MESO_VALUE.iter().filter(|(c, _)| *c != base && chart.currencies().contains(c)).map(|(c, v)| (*c, *v)).collect()
}

/// One lock set the player could keep after an outcome.
pub struct Choice {
    pub lock: State,
    /// The optimal policy's pick.
    pub best: bool,
}

/// A reset outcome that shows exactly one new target.
pub struct SingleHit {
    pub hit: Hit,
    pub p: f64,
    /// The board is complete: nothing left to choose.
    pub completes: bool,
    /// The policy's pick (when not complete).
    pub best: State,
}

pub struct Session {
    pub goal: Goal,
    pub problem: Problem,
    pub solution: Solution,
    /// Display name per target position.
    pub names: Vec<String>,
}

impl Session {
    /// Solve the optimal policy; `None` if the targets cannot all be placed, or none of them
    /// asks the top grade: the first line always rolls it, so such a goal names no real
    /// ability (user decision, 2026-12-08).
    pub fn new(goal: Goal) -> Option<Self> {
        if !goal.grades.contains(&TARGET_GRADES[0]) {
            return None;
        }
        let chart = Chart::load(ABILITY_GRADE, goal.reset_type());
        let accept = strategy::grade_or_above(&chart, &goal.grades);
        let prices = chart.prices(goal.event);
        let meso = chart.meso_values(&goal.rates);
        let names = goal.targets.iter().map(|&o| chart.names[o].clone()).collect();
        let problem = Problem::build(chart, accept, goal.floors.clone(), goal.targets.clone());
        let solution = strategy::solve(&problem, &prices, &meso)?;
        Some(Self { goal, problem, solution, names })
    }

    pub fn chart(&self) -> &Chart {
        &self.problem.chart
    }

    pub fn lines(&self) -> Vec<usize> {
        self.chart().lines()
    }

    /// Sort key: cheapest first; exact ties (mirror-image lines) in line order, not noise.
    fn rank(&self, s: &State) -> (f64, State) {
        let value: f64 = format!("{:.8e}", self.solution.value[s]).parse().expect("float");
        (value, s.clone())
    }

    /// Every lock set the player could keep after seeing `shown` from `s`, cheapest first.
    pub fn choices(&self, s: &State, shown: &State) -> Vec<Choice> {
        let best = &self.solution.policy[s][shown];
        let mut options = self.problem.options(shown);
        options.sort_by(|a, b| {
            let (ra, rb) = (self.rank(a), self.rank(b));
            ra.0.total_cmp(&rb.0).then_with(|| ra.1.cmp(&rb.1))
        });
        options.into_iter().map(|lock| Choice { best: &lock == best, lock }).collect()
    }

    /// `shown` without the new hits no board can be completed with: locked alone, such a hit
    /// leaves some other target without a line, so showing it is as good as not showing it.
    /// The screens' reading only; the solver keeps every outcome.
    fn useful(&self, s: &State, shown: &State) -> State {
        let kept = |h: &&Hit| s.hits().contains(h) || self.problem.completable(&State::new([**h]));
        State::new(shown.hits().iter().filter(kept).copied())
    }

    /// Outcomes of one reset from `s` that show exactly one new useful target, likeliest
    /// first. Outcomes that differ only in useless hits are one row.
    pub fn single_hits(&self, s: &State) -> Vec<SingleHit> {
        // hit -> (P, the likeliest outcome behind it and its P)
        let mut rows: BTreeMap<Hit, (f64, f64, &State)> = BTreeMap::new();
        for (shown, p) in &self.problem.shown[s] {
            let new = self.useful(s, shown).minus(s);
            let &[hit] = new.hits() else { continue };
            let row = rows.entry(hit).or_insert((0.0, *p, shown));
            row.0 += p;
            if *p > row.1 {
                (row.1, row.2) = (*p, shown);
            }
        }
        let mut out: Vec<SingleHit> = rows
            .into_iter()
            .map(|(hit, (p, _, shown))| {
                let completes = self.problem.terminal(shown);
                let best = if completes { shown.clone() } else { self.solution.policy[s][shown].clone() };
                SingleHit { hit, p, completes, best }
            })
            .collect();
        out.sort_by(|a, b| b.p.total_cmp(&a.p).then_with(|| a.hit.cmp(&b.hit)));
        out
    }

    /// The outcome where no new target shows, if it can happen: its odds and the policy's
    /// pick, which may release locks.
    pub fn no_hit(&self, s: &State) -> Option<(f64, State)> {
        let (_, p) = self.problem.shown[s].iter().find(|(shown, _)| shown == s)?;
        Some((*p, self.solution.policy[s][s].clone()))
    }

    /// P(one reset from `s` shows two or more new useful targets without completing the board):
    /// the outcomes only "결과 입력" lists.
    pub fn multi_hit_mass(&self, s: &State) -> f64 {
        self.problem.shown[s]
            .iter()
            .filter(|(shown, _)| self.useful(s, shown).minus(s).len() >= 2 && !self.problem.terminal(shown))
            .map(|(_, p)| p)
            .sum()
    }

    /// P(one reset from `s` completes the board).
    pub fn completion(&self, s: &State) -> f64 {
        self.problem.completion(s)
    }

    pub fn mean(&self, s: &State) -> &[f64] {
        &self.solution.remaining[s]
    }

    /// The grade target position `t` is written in on `line`: the lowest one that counts for
    /// it and can show there, so a `unique` target on a line that only rolls higher reads as
    /// that higher grade.
    pub fn grade_on(&self, line: usize, t: usize) -> &'static str {
        let chart = self.chart();
        let option = self.goal.targets[t];
        let shows = |grade: &&str| {
            let g = chart.grade_index(grade);
            chart.line_grade[&line][g] * chart.option[option][g] * self.problem.counts[&line][t][g] > 0.0
        };
        TARGET_GRADES.into_iter().rev().find(shows).unwrap_or(self.goal.grades[t])
    }

    /// Target positions that can show on `line` at a grade that counts, among `allowed`.
    pub fn fitting(&self, line: usize, allowed: impl Fn(usize) -> bool) -> Vec<usize> {
        (0..self.goal.targets.len()).filter(|&t| allowed(t) && self.problem.fits(line, t)).collect()
    }
}

/// Per-state values, for the parity test: state -> (value, mean).
pub fn state_table(session: &Session) -> HashMap<State, (f64, Vec<f64>)> {
    session.problem.states.iter().map(|s| (s.clone(), (session.solution.value[s], session.mean(s).to_vec()))).collect()
}
