//! The round as a Markov chain over option levels.
//!
//! Every attempt raises exactly one option by one level, so the attempts used are the sum of
//! the levels. The two sub options can be swapped freely in game, so a state keeps only the
//! larger (`big`) and the smaller (`small`) sub. An attempt raises the main option with the
//! chance of its level (times the event factor from the event's level up), and otherwise
//! one of the subs, each half of the rest; a capped sub hands its half to the other.

use crate::data::Tables;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct State {
    pub main: usize,
    pub big: usize,
    pub small: usize,
}

impl State {
    /// The state with the subs in order.
    pub fn new(main: usize, sub1: usize, sub2: usize) -> State {
        State { main, big: sub1.max(sub2), small: sub1.min(sub2) }
    }

    pub fn attempts(self) -> usize {
        self.main + self.big + self.small
    }
}

/// What the player wants: main at `main` or above, and one sub at `sub` or above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Goal {
    pub main: usize,
    pub sub: usize,
}

impl Goal {
    pub fn met(self, s: State) -> bool {
        s.main >= self.main && s.big >= self.sub
    }

    /// Whether one round can meet the goal at all: no level past the cap, and no more levels
    /// than a round has attempts.
    pub fn fits(self, tables: &Tables) -> bool {
        let max = tables.max_level;
        self.main <= max && self.sub <= max && self.main + self.sub <= tables.attempts
    }

    /// Whether `left` more attempts could still meet the goal from `s`.
    pub fn reachable(self, s: State, left: usize) -> bool {
        self.main.saturating_sub(s.main) + self.sub.saturating_sub(s.big) <= left
    }
}

/// The inputs of one calculation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Case {
    pub goal: Goal,
    /// Meso one fragment is worth.
    pub fragment_meso: f64,
    /// Meso one reset costs.
    pub reset_meso: f64,
    /// The main-chance event is on.
    pub event: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseError {
    /// The goal asks for a level above the cap, or more levels than a round has.
    Unreachable,
}

/// One case's chain: the chances and costs by main level, and every state by attempts used.
#[derive(Debug, Clone)]
pub struct Model {
    pub case: Case,
    pub attempts: usize,
    pub reset_after: usize,
    pub max_level: usize,
    /// Main chance by main level, the event applied.
    chance: Vec<f64>,
    fragments: Vec<u32>,
    /// `layers[n]`: every state with `n` attempts used.
    pub layers: Vec<Vec<State>>,
}

impl Model {
    pub fn new(tables: &Tables, case: Case) -> Result<Model, CaseError> {
        if !case.goal.fits(tables) {
            return Err(CaseError::Unreachable);
        }
        let max = tables.max_level;
        let chance = tables
            .main_chance
            .iter()
            .enumerate()
            .map(|(level, &p)| {
                let boosted = case.event && level >= tables.event_min_level;
                (if boosted { p * tables.event_factor } else { p }).min(1.0)
            })
            .collect();
        let mut layers = vec![Vec::new(); tables.attempts + 1];
        for main in 0..=max {
            for big in 0..=max {
                for small in 0..=big {
                    let s = State { main, big, small };
                    if let Some(layer) = layers.get_mut(s.attempts()) {
                        layer.push(s);
                    }
                }
            }
        }
        Ok(Model {
            case,
            attempts: tables.attempts,
            reset_after: tables.reset_after,
            max_level: max,
            chance,
            fragments: tables.fragments.clone(),
            layers,
        })
    }

    /// Index of `s` in a flat per-state array of `self.size()` entries.
    pub fn index(&self, s: State) -> usize {
        let side = self.max_level + 1;
        (s.main * side + s.big) * side + s.small
    }

    pub fn size(&self) -> usize {
        (self.max_level + 1).pow(3)
    }

    /// Fragments the next attempt from `s` costs.
    pub fn fragments(&self, s: State) -> f64 {
        f64::from(self.fragments[s.main])
    }

    /// The largest number of fragments every attempt's cost is a whole multiple of.
    pub fn fragment_unit(&self) -> u32 {
        fn gcd(a: u32, b: u32) -> u32 {
            if b == 0 { a } else { gcd(b, a % b) }
        }
        self.fragments.iter().copied().fold(0, gcd)
    }

    /// Meso the next attempt from `s` costs.
    pub fn attempt_meso(&self, s: State) -> f64 {
        self.fragments(s) * self.case.fragment_meso
    }

    /// Whether the round may be reset at `s` (and must, at its end).
    pub fn can_reset(&self, s: State) -> bool {
        s.attempts() >= self.reset_after
    }

    /// The states one attempt from `s` leads to, with their chances (zero-chance ones left out).
    /// No allocation: it runs once per state in every pass of every solve.
    pub fn next(&self, s: State) -> impl Iterator<Item = (f64, State)> {
        let max = self.max_level;
        let up = if s.main < max { self.chance[s.main] } else { 0.0 };
        let main = (s.main < max).then(|| State { main: s.main + 1, ..s });
        let big = (s.big < max).then(|| State::new(s.main, s.big + 1, s.small));
        let small = (s.small < max).then(|| State::new(s.main, s.big, s.small + 1));
        let share = (1.0 - up) / (usize::from(big.is_some()) + usize::from(small.is_some())) as f64;
        [(up, main), (share, big), (share, small)]
            .into_iter()
            .filter_map(|(p, t)| t.filter(|_| p > 0.0).map(|t| (p, t)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(event: bool) -> Model {
        let case = Case { goal: Goal { main: 7, sub: 0 }, fragment_meso: 1.0, reset_meso: 0.0, event };
        Model::new(&Tables::load(), case).unwrap()
    }

    #[test]
    fn capped_sub_hands_its_share_over() {
        let m = model(false);
        let next: Vec<_> = m.next(State::new(0, 10, 0)).collect();
        assert_eq!(next.len(), 2);
        assert!((next[0].0 - 0.35).abs() < 1e-12);
        assert_eq!(next[1].1, State::new(0, 10, 1));
        assert!((next[1].0 - 0.65).abs() < 1e-12);
    }

    #[test]
    fn event_multiplies_from_its_level() {
        let m = model(true);
        let up = |main| m.next(State::new(main, 0, 0)).next().unwrap().0;
        assert!((up(4) - 0.20).abs() < 1e-12);
        assert!((up(5) - 0.24).abs() < 1e-12);
        assert!((up(9) - 0.06).abs() < 1e-12);
        // main at the cap: only the subs move
        assert_eq!(m.next(State::new(10, 0, 0)).count(), 2);
    }

    #[test]
    fn goals_beyond_a_round_are_refused() {
        let tables = Tables::load();
        let case = |main, sub| Case { goal: Goal { main, sub }, fragment_meso: 1.0, reset_meso: 0.0, event: false };
        assert!(Model::new(&tables, case(10, 10)).is_ok());
        assert_eq!(Model::new(&tables, case(11, 0)).unwrap_err(), CaseError::Unreachable);
        assert_eq!(Model::new(&tables, case(10, 11)).unwrap_err(), CaseError::Unreachable);
    }
}
