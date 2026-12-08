//! What a goal is, and the few decisions that are the user's rather than the game's.
//! No display code here.

use crate::data::{self, Behaviour};
use crate::fixed::Milli;
use crate::format::num;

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

    pub fn label(self) -> &'static str {
        match self {
            Kind::Weapon => "무기",
            Kind::Armor => "그 외 장비",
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
pub const WEAPON_REQUIRED_LABEL: &str = "공격력/마력";
pub const DEFAULT_ATTACK_TIER: i64 = 6;
/// 데몬 어벤져 aims at HP by tier, on any item.
pub const DEMON_AVENGER_REQUIRED: &str = "max_hp";
pub const DEMON_AVENGER_REQUIRED_LABEL: &str = "최대 HP";

/// Targets needing more expected uses than this (probability under 0.01%) are not shown.
pub const MAX_EXPECTED_USES: u64 = 10_000;

/// Components a weight can be given for: (key, what one unit of it is called), in the order
/// they are asked.
pub const COMPONENTS: [(&str, &str); 8] = [
    ("str", "STR 1"),
    ("dex", "DEX 1"),
    ("int", "INT 1"),
    ("luk", "LUK 1"),
    ("attack", "공격력 1"),
    ("magic", "마력 1"),
    ("all_stat", "올스탯 1%"),
    // 데미지% and 보스 몬스터 데미지% together: against a boss 1% of either is the same gain, so
    // options.csv sends both options to this one component (user decision 2026-12-08).
    ("damage", "보총뎀 1%"),
];

/// What the weights are called: how much one unit of a component is worth, in main stat.
pub const WEIGHTS_LABEL: &str = "스탯 효율";

/// Weights used when none is given, instead of 0: the TUI prefills them and `export` assumes
/// them (user decision 2026-12-08). 1% all-stat = 10 main stat is the conversion every
/// MapleStory player uses. Mirrored in `verify/game.py`.
pub const DEFAULT_WEIGHTS: [(&str, Milli); 1] = [("all_stat", Milli::whole(10))];

pub fn default_weight(component: &str) -> Milli {
    DEFAULT_WEIGHTS.iter().find(|(key, _)| *key == component).map_or(Milli::ZERO, |(_, weight)| *weight)
}

fn component_label(key: &str) -> &'static str {
    COMPONENTS
        .iter()
        .find(|(component, _)| *component == key)
        .map(|(_, label)| *label)
        .unwrap_or_else(|| panic!("no component {key:?}"))
}

/// Components that carry a value on this item, i.e. the weights worth asking for.
pub fn weight_components(kind: Kind, level: u32) -> Vec<&'static str> {
    let options = data::options(kind.key(), level);
    let scored = |key: &str| {
        options
            .iter()
            .any(|option| matches!(option.behaviour, Behaviour::Scored { .. }) && option.components.contains(&key))
    };
    COMPONENTS.iter().map(|(key, _)| *key).filter(|key| scored(key)).collect()
}

/// A lowest accepted tier in words: the attack tier as a tier (its value depends on the
/// weapon), an HP tier as the HP it gives at `level`.
pub fn attack_at_least(tier: i64) -> String {
    format!("{tier}단계 이상")
}

pub fn hp_at_least(level: u32, tier: i64) -> String {
    format!("{} 이상", num((tier * data::max_hp_per_tier(level)) as u128))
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

    /// The goal without its target, in words, as (label, value) rows; always the same rows,
    /// a value being None when the goal has no such thing.
    pub fn summary(&self) -> Vec<(String, Option<String>)> {
        let job = if self.demon_avenger { " · 데몬 어벤져" } else { "" };
        let conditions: Vec<String> = self
            .attack_tier
            .map(|tier| format!("{WEAPON_REQUIRED_LABEL} {}", attack_at_least(tier)))
            .into_iter()
            .collect();
        let hp = self.hp_tier.map(|tier| format!("{DEMON_AVENGER_REQUIRED_LABEL} {}", hp_at_least(self.level, tier)));
        let conditions: Vec<String> = conditions.into_iter().chain(hp).collect();
        let weights: Vec<String> = self
            .weights
            .iter()
            .filter(|(_, weight)| !weight.is_zero())
            .map(|(key, weight)| format!("{} = {weight}", component_label(key)))
            .collect();
        let joined = |parts: Vec<String>| (!parts.is_empty()).then(|| parts.join(" · "));
        vec![
            ("아이템".to_string(), Some(format!("{}레벨 {}{job}", self.level, self.kind.label()))),
            ("필수 옵션".to_string(), joined(conditions)),
            (WEIGHTS_LABEL.to_string(), joined(weights)),
        ]
    }
}
