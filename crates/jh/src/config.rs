//! Item settings -> solver Params. No display code here.

use crate::data;
use crate::solver::Params;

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

pub fn build_params(config: &ItemConfig) -> Params {
    let part = data::load_part(config.part);
    let costs = data::scroll_costs(&part, config.level);
    let rates = data::success_rates(config.fever);
    let max_bonus = data::bonus_cap_total();
    assert!(config.bonus <= max_bonus, "bonus {}%p is outside 0..{max_bonus}", config.bonus);
    for count in [config.free_whites, config.free_innocents] {
        assert!(count <= MAX_FREE_ITEMS, "{count} free items is over the cap {MAX_FREE_ITEMS}");
    }

    // A halved cost is rounded against the player, i.e. up.
    let cost = |full: f64| {
        if config.half { (full / 2.0).ceil() } else { full }
    };
    let innocent_key = if config.ark { "ark_innocent" } else { "innocent" };

    Params {
        n_slots: part.n_slots,
        success_rate: (data::lookup(&rates, config.kind) + config.bonus as f64 / 100.0).min(1.0),
        scroll_cost: cost(data::lookup(&costs, config.kind)),
        white_cost: cost(data::special_cost("white")),
        innocent_cost: cost(data::special_cost(innocent_key)),
        free_whites: config.free_whites,
        free_innocents: config.free_innocents,
    }
}
