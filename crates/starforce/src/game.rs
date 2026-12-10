//! The star force game, read from `data/*.csv`, as a Markov chain over stars.
//!
//! A state is the star an item sits at. An attempt at star `s` costs meso and ends in success
//! (`s + 1`, or `s + 2` under the 1+1 event), failure (stay at `s`) or destruction. A destroyed
//! item takes one of two exits:
//!
//! - restart: pay `restart_spare_items` spare items (노작, 1), go to `destroy_star` (12);
//! - recover: pay the recovery meso and its spare items, go back to `min(s, recovery_max_star)`.
//!
//! Amounts are exact integer meso; probabilities are exact fractions until they enter the
//! solvers as `f64`.

use crate::data::Tables;
use crate::ratio::Ratio;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mvp {
    None,
    Silver,
    Gold,
    Diamond,
}

impl Mvp {
    fn rule(self) -> Option<&'static str> {
        match self {
            Mvp::None => None,
            Mvp::Silver => Some("mvp_silver"),
            Mvp::Gold => Some("mvp_gold"),
            Mvp::Diamond => Some("mvp_diamond"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    pub level: u32,
    /// Current star; with `destroyed`, the star the item was destroyed at.
    pub start: usize,
    pub target: usize,
    /// Meso value of one spare item (노작).
    pub spare: i64,
    pub destroyed: bool,
    /// Destroy chance -30% at or below `sunday_max_star`.
    pub sunday: bool,
    /// 30% attempt cost event.
    pub discount: bool,
    pub mvp: Mvp,
    pub pc_room: bool,
    /// 20% recovery meso event.
    pub recovery_discount: bool,
    /// A success at or below `plus_one_max_star` gains `plus_one_gain` stars.
    pub plus_one: bool,
    /// 100% success at the stars marked in attempt.csv.
    pub sure_success: bool,
    /// User fixes, (star, on); a star left out is chosen by the policy. Attempts at 15/16/17.
    pub protect: Vec<(usize, bool)>,
    /// User fixes for destroyed-at stars.
    pub recover: Vec<(usize, bool)>,
}

impl Case {
    /// The event switches by the keys the page and `view::event_labels` name them with.
    pub fn events(&self) -> [(&'static str, bool); 5] {
        [
            ("discount", self.discount),
            ("sunday", self.sunday),
            ("plus_one", self.plus_one),
            ("sure_success", self.sure_success),
            ("recovery_discount", self.recovery_discount),
        ]
    }

    /// The same switches, to set.
    pub fn events_mut(&mut self) -> [(&'static str, &mut bool); 5] {
        [
            ("discount", &mut self.discount),
            ("sunday", &mut self.sunday),
            ("plus_one", &mut self.plus_one),
            ("sure_success", &mut self.sure_success),
            ("recovery_discount", &mut self.recovery_discount),
        ]
    }

    pub fn new(level: u32, start: usize, target: usize, spare: i64) -> Case {
        Case {
            level,
            start,
            target,
            spare,
            destroyed: false,
            sunday: false,
            discount: false,
            mvp: Mvp::None,
            pc_room: false,
            recovery_discount: false,
            plus_one: false,
            sure_success: false,
            protect: Vec::new(),
            recover: Vec::new(),
        }
    }
}

/// One way to attempt at a star: its meso cost and outcome chances.
#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    pub cost: i64,
    /// The star a success reaches (capped at the target).
    pub up: usize,
    pub success: Ratio,
    pub fail: Ratio,
    pub destroy: Ratio,
    pub protect: bool,
}

impl Action {
    /// The attempt surely succeeds: neither failure nor destruction can happen.
    pub fn sure(&self) -> bool {
        self.fail.is_zero() && self.destroy.is_zero()
    }
}

/// One way out of a destroyed state.
#[derive(Debug, Clone, PartialEq)]
pub struct Exit {
    pub to: usize,
    pub meso: i64,
    pub spare_items: u32,
    pub recover: bool,
}

#[derive(Debug, Clone)]
pub struct Model {
    pub case: Case,
    /// Transient stars, ascending and contiguous; `case.target` absorbs.
    pub states: Vec<usize>,
    /// Indexed by star: the allowed ways to attempt (1 or 2; empty off `states`).
    pub actions: Vec<Vec<Action>>,
    /// Indexed by destroyed-at star: the allowed exits (1 or 2; empty if unreachable).
    pub exits: Vec<Vec<Exit>>,
}

impl Model {
    pub fn total(&self, meso: i64, spare_items: u32) -> i64 {
        meso + i64::from(spare_items) * self.case.spare
    }
}

/// Discount factor of an attempt: (1 - event) * (1 - MVP - PC room), the latter capped.
fn cost_factor(tables: &Tables, case: &Case, star: usize) -> Ratio {
    let mut flat = Ratio::ZERO;
    if star <= tables.rule_star("flat_discount_max_star") {
        if let Some(rule) = case.mvp.rule() {
            flat = flat + tables.rule(rule);
        }
        if case.pc_room {
            flat = flat + tables.rule("pc_room");
        }
    }
    let event = if case.discount { tables.rule("discount_event") } else { Ratio::ZERO };
    (Ratio::ONE - event) * (Ratio::ONE - flat)
}

pub fn destroy_chance(tables: &Tables, case: &Case, star: usize) -> Ratio {
    let row = &tables.attempts[star];
    if case.sure_success && row.sure_event {
        return Ratio::ZERO;
    }
    let mut destroy = (Ratio::ONE - row.success) * row.destroy_ratio;
    if case.sunday && star <= tables.rule_star("sunday_max_star") {
        destroy = destroy * tables.rule("sunday_destroy_factor");
    }
    destroy
}

/// Keep [off, on] options as they are, or only the one the user fixed.
fn pick<T>(mut options: Vec<T>, key: usize, fixes: &[(usize, bool)]) -> Vec<T> {
    if options.len() < 2 {
        return options;
    }
    match fixes.iter().find(|(s, _)| *s == key) {
        Some(&(_, on)) => vec![options.swap_remove(usize::from(on))],
        None => options,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildError {
    UnknownLevel(u32),
    BadRange,
    CannotDestroy(usize),
}

/// Some attempt on the way from the start to the target can destroy the item.
pub fn can_destroy(tables: &Tables, case: &Case) -> bool {
    (case.start..case.target).any(|s| !destroy_chance(tables, case, s).is_zero())
}

pub fn build(tables: &Tables, case: &Case) -> Result<Model, BuildError> {
    let max = tables.max_star(case.level).ok_or(BuildError::UnknownLevel(case.level))?;
    if !(case.start < case.target && case.target <= max) {
        return Err(BuildError::BadRange);
    }
    let restart_star = tables.rule_star("destroy_star");
    let can_destroy = can_destroy(tables, case);
    if case.destroyed && tables.attempts[case.start].destroy_ratio.is_zero() {
        return Err(BuildError::CannotDestroy(case.start));
    }
    let low = if can_destroy || case.destroyed { case.start.min(restart_star) } else { case.start };
    let states: Vec<usize> = (low..case.target).collect();

    let plus_one = tables.rule_star("plus_one_max_star");
    let protect_stars = tables.protect_stars();
    let surcharge = tables.rule_int("protect_surcharge");
    let mut actions = vec![Vec::new(); case.target];
    for &s in &states {
        let row = &tables.attempts[s];
        let base = tables.base_cost(case.level, s);
        // discounts round against the player
        let cost = (Ratio::int(base.into()) * cost_factor(tables, case, s)).ceil() as i64;
        let gain = if case.plus_one && s <= plus_one { tables.rule_star("plus_one_gain") } else { 1 };
        let up = (s + gain).min(case.target);
        let success = if case.sure_success && row.sure_event { Ratio::ONE } else { row.success };
        let destroy = destroy_chance(tables, case, s);
        let mut options =
            vec![Action { cost, up, success, fail: Ratio::ONE - success - destroy, destroy, protect: false }];
        if protect_stars.contains(&s) && !destroy.is_zero() {
            // the surcharge is never discounted
            let fail = Ratio::ONE - success;
            options.push(Action {
                cost: cost + surcharge * base,
                up,
                success,
                fail,
                destroy: Ratio::ZERO,
                protect: true,
            });
        }
        actions[s] = pick(options, s, &case.protect);
    }

    let recovery_factor =
        Ratio::ONE - if case.recovery_discount { tables.rule("recovery_discount_event") } else { Ratio::ZERO };
    let recovery_max = tables.rule_star("recovery_max_star");
    let mut exits = vec![Vec::new(); case.target.max(case.start + 1)];
    let mut reachable: Vec<usize> =
        states.iter().copied().filter(|&s| actions[s].iter().any(|a| !a.destroy.is_zero())).collect();
    if case.destroyed && !reachable.contains(&case.start) {
        reachable.push(case.start);
    }
    for s in reachable {
        let restart_items = tables.rule_int("restart_spare_items") as u32;
        let mut options = vec![Exit { to: restart_star, meso: 0, spare_items: restart_items, recover: false }];
        let back = s.min(recovery_max);
        if let Some((meso, items)) = tables.recovery(back, case.level) {
            let meso = (Ratio::int(meso.into()) * recovery_factor).ceil() as i64;
            options.push(Exit { to: back, meso, spare_items: items, recover: true });
        }
        exits[s] = pick(options, s, &case.recover);
    }
    Ok(Model { case: case.clone(), states, actions, exits })
}
