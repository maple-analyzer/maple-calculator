//! Everything the screen shows, computed once. Display code only formats this.

use crate::config::{ItemConfig, build_params};
use crate::solver::{Action, Actions, Components, Params, Solution, State, option_totals, solve_optimal};

/// The state-independent work for one item. Kept by the TUI so changing only the state
/// does not re-solve.
pub struct SolvedItem {
    pub config: ItemConfig,
    pub params: Params,
    pub solution: Solution,
}

impl SolvedItem {
    pub fn new(config: ItemConfig) -> Self {
        let params = build_params(&config);
        let solution = solve_optimal(&params);
        Self { config, params, solution }
    }
}

pub struct Report {
    pub config: ItemConfig,
    pub params: Params,
    pub state: State,
    pub start_total: f64,               // optimal expectation from 0/0/N
    pub current_components: Components, // optimal expectation from `state`
    pub options: Vec<(Action, f64)>,    // expected total after each legal action now
    pub policy: Actions,                // best action per (s, f) at the current free-item level
}

impl Report {
    pub fn current_total(&self) -> f64 {
        self.current_components.dot(&self.params.prices())
    }

    pub fn best_action(&self) -> Action {
        self.policy[&self.state]
    }
}

pub fn build_report(item: &SolvedItem, state: State) -> Report {
    let (succ, fail) = state;
    let n_slots = item.params.n_slots;
    assert!(
        succ + fail <= n_slots && !(succ == n_slots && fail != 0),
        "state {succ}/{fail} does not fit {n_slots} slots"
    );
    Report {
        config: item.config.clone(),
        params: item.params.clone(),
        state,
        start_total: item.solution.total((0, 0)),
        current_components: item.solution.components(state),
        options: option_totals(&item.solution, state),
        policy: item.solution.top().actions.clone(),
    }
}
