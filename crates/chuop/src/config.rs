//! What a goal is, and the few decisions that are the user's rather than the game's.
//! No display code here.

use crate::data::{self, Behaviour};
use crate::fixed::Milli;

/// Item kind; `key` is the options.csv column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Weapon,
    Armor,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Weapon, Kind::Armor];

    pub fn key(self) -> &'static str {
        match self {
            Kind::Weapon => "weapon",
            Kind::Armor => "armor",
        }
    }

    pub fn from_key(key: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.key() == key)
    }
}

// Required options (docs/model.md § Goal; user decisions 2026-12-07).
/// A weapon is aimed at by the tier of its attack option. `magic` is its mirror image, so
/// one computation serves both and the other one is junk.
pub const WEAPON_REQUIRED: &str = "attack";
pub const DEFAULT_ATTACK_TIER: i64 = 6;
/// 데몬 어벤져 aims at HP by tier, on any item.
pub const DEMON_AVENGER_REQUIRED: &str = "max_hp";

/// Targets needing more expected uses than this (probability under 0.01%) are not shown.
pub const MAX_EXPECTED_USES: u64 = 10_000;

/// Components a weight can be given for, in the order they are asked; `view::component_unit`
/// says what one unit of each is called.
pub const COMPONENTS: [&str; 8] = [
    "str", "dex", "int", "luk", "attack", "magic", "all_stat",
    // 데미지% and 보스 몬스터 데미지% together: against a boss 1% of either is the same gain, so
    // options.csv sends both options to this one component (user decision 2026-12-08).
    "damage",
];

/// Weights used when none is given, instead of 0: the form prefills them and `export` assumes
/// them (user decision 2026-12-08): STR as the main stat, with the usual conversions of
/// attack, all-stat % and boss damage % into it. Mirrored in `verify/game.py`.
pub const DEFAULT_WEIGHTS: [(&str, Milli); 4] = [
    ("str", Milli::whole(1)),
    ("attack", Milli::whole(3)),
    ("all_stat", Milli::whole(10)),
    ("damage", Milli::whole(14)),
];

pub fn default_weight(component: &str) -> Milli {
    DEFAULT_WEIGHTS.iter().find(|(key, _)| *key == component).map_or(Milli::ZERO, |(_, weight)| *weight)
}

/// Components that carry a value on this item, i.e. the weights worth asking for.
pub fn weight_components(kind: Kind, level: u32) -> Vec<&'static str> {
    let options = data::options(kind.key(), level);
    let scored = |key: &str| {
        options
            .iter()
            .any(|option| matches!(option.behaviour, Behaviour::Scored { .. }) && option.components.contains(&key))
    };
    COMPONENTS.into_iter().filter(|key| scored(key)).collect()
}

/// Build with `Goal::new`, which is what makes the field notes below true.
#[derive(Debug, Clone, PartialEq)]
pub struct Goal {
    pub kind: Kind,
    pub level: u32,
    pub demon_avenger: bool,
    /// Lowest accepted tier of the weapon's attack option. Some exactly when `kind` is a weapon.
    pub attack_tier: Option<i64>,
    /// Lowest accepted HP tier for 데몬 어벤져; None when HP need not appear, and always None
    /// for other jobs.
    pub hp_tier: Option<i64>,
    /// Score per unit of a component; components left out weigh 0.
    pub weights: Vec<(&'static str, Milli)>,
    /// Zero when no weight is set: nothing scores, so there is no score to aim at.
    pub target: Milli,
}

impl Goal {
    /// The one place a goal is put together; tiers and target that do not apply are dropped.
    pub fn new(
        kind: Kind,
        level: u32,
        demon_avenger: bool,
        attack_tier: Option<i64>,
        hp_tier: Option<i64>,
        weights: Vec<(&'static str, Milli)>,
        target: Milli,
    ) -> Goal {
        let mut goal = Goal {
            kind,
            level,
            demon_avenger,
            attack_tier: attack_tier.filter(|_| kind == Kind::Weapon),
            hp_tier: hp_tier.filter(|_| demon_avenger),
            weights,
            target,
        };
        if !goal.has_weights() {
            goal.target = Milli::ZERO;
        }
        goal
    }

    /// Options that must appear, each with its lowest accepted tier.
    pub fn required(&self) -> Vec<(&'static str, i64)> {
        let mut required = Vec::new();
        if let Some(tier) = self.attack_tier {
            required.push((WEAPON_REQUIRED, tier));
        }
        if let Some(tier) = self.hp_tier {
            required.push((DEMON_AVENGER_REQUIRED, tier));
        }
        required
    }

    pub fn weight(&self, component: &str) -> Milli {
        self.weights.iter().find(|(key, _)| *key == component).map(|(_, weight)| *weight).unwrap_or(Milli::ZERO)
    }

    pub fn has_weights(&self) -> bool {
        self.weights.iter().any(|(_, weight)| !weight.is_zero())
    }
}
