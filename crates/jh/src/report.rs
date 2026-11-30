//! Everything the screen shows, computed once. Display code only formats this.

use crate::config::{ItemConfig, build_params};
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
