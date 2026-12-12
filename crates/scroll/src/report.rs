//! Everything the screen shows, computed once. Display code only formats this.

use crate::chaos::{ChaosSolution, ChaosState, solve_chaos};
use crate::config::{ChaosConfig, ChaosError, ChaosGoal, ItemConfig, build_chaos, build_params, score_units};
use crate::solver::{Action, Actions, Components, Params, Solution, State, option_totals, solve_optimal};

/// The state-independent work for one item. Kept by the TUI so changing only the state
/// does not re-solve.
pub struct SolvedItem {
    pub config: ItemConfig,
    pub solution: Solution, // its `params` are the ones built from `config`
}

impl SolvedItem {
    pub fn new(config: ItemConfig) -> Self {
        let solution = solve_optimal(&build_params(&config));
        Self { config, solution }
    }
}

pub struct Report {
    pub config: ItemConfig,
    pub params: Params,
    pub state: State,
    pub start_total: f64,               // optimal expectation from 0/0/N
    pub current_total: f64,             // optimal expectation from `state`
    pub current_components: Components, // optimal expectation from `state`
    pub options: Vec<(Action, f64)>,    // expected total after each legal action now
    pub policy: Actions,                // best action per (s, f) at the current free-item level
}

impl Report {
    pub fn best_action(&self) -> Action {
        self.policy[&self.state]
    }
}

pub fn build_report(item: &SolvedItem, state: State) -> Report {
    let (succ, fail) = state;
    let solution = &item.solution;
    let policy = &solution.top().actions;
    assert!(policy.contains_key(&state), "state {succ}/{fail} does not fit {} slots", solution.params.n_slots);
    Report {
        config: item.config.clone(),
        params: solution.params.clone(),
        state,
        start_total: solution.total((0, 0)),
        current_total: solution.total(state),
        current_components: solution.components(state),
        options: option_totals(solution, state),
        policy: policy.clone(),
    }
}

// --- 놀긍작 ----------------------------------------------------------------------------------

/// One solved 놀긍작 goal. Kept by the page so changing only the state does not re-solve.
pub struct SolvedChaos {
    pub config: ChaosConfig,
    pub goal: ChaosGoal,
    pub solution: ChaosSolution,
}

impl SolvedChaos {
    pub fn new(config: ChaosConfig) -> Result<Self, ChaosError> {
        let goal = build_chaos(&config)?;
        let solution = solve_chaos(&goal.params);
        Ok(Self { config, goal, solution })
    }

    /// Score units -> thousandths.
    pub fn score_of(&self, units: usize) -> i64 {
        units as i64 * self.goal.unit
    }

    /// The highest score (thousandths) `succ` successes can have below the target.
    pub fn reach_score(&self, succ: usize) -> i64 {
        self.score_of(self.solution.reach(succ))
    }
}

/// Why a 놀긍작 state cannot be shown.
#[derive(Debug, Clone, PartialEq)]
pub enum ChaosStateError {
    /// More attempts than the item has slots.
    TooMany { n_slots: usize },
    /// A score these successes cannot have reached; `best` is the highest they can (thousandths).
    ScoreTooHigh { best: i64 },
}

pub struct ChaosReport<'a> {
    pub item: &'a SolvedChaos,
    /// The state in score units.
    pub state: ChaosState,
    /// The score as typed, in thousandths.
    pub score: i64,
    pub start_total: f64,
    pub current_total: f64,
    pub current_components: Components,
    /// Expected total meso after each legal action now; empty once the target is reached.
    pub options: Vec<(Action, f64)>,
}

impl ChaosReport<'_> {
    pub fn best_action(&self) -> Action {
        self.item.solution.action(self.state)
    }

    pub fn reached(&self) -> bool {
        self.state.2 >= self.item.goal.params.target
    }
}

/// `score` in thousandths.
pub fn build_chaos_report(
    item: &SolvedChaos,
    succ: usize,
    fail: usize,
    score: i64,
) -> Result<ChaosReport<'_>, ChaosStateError> {
    let params = &item.goal.params;
    if succ + fail > params.n_slots {
        return Err(ChaosStateError::TooMany { n_slots: params.n_slots });
    }
    let units = score_units(score, item.goal.unit);
    let possible =
        if units >= params.target { item.solution.reaches_target(succ) } else { units <= item.solution.reach(succ) };
    if !possible {
        return Err(ChaosStateError::ScoreTooHigh { best: item.reach_score(succ) });
    }
    let state = (succ, fail, units.min(params.target));
    let solution = &item.solution;
    Ok(ChaosReport {
        item,
        state,
        score,
        start_total: solution.total((0, 0, 0)),
        current_total: solution.total(state),
        current_components: solution.components(state),
        options: solution.option_totals(state),
    })
}
