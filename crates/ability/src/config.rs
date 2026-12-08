//! What the player chose to look at, mirrored from `ability/config.py`. Not game data: game
//! numbers live only in data/*.csv (see `data`).

/// The ability grade whose resets are priced (`ABILITY_GRADE`).
pub const ABILITY_GRADE: &str = "legendary";

/// Grades a player can ask of one target, top grade first (`TARGET_GRADES`). A target counts
/// at its grade or any higher one.
pub const TARGET_GRADES: [&str; 2] = ["legendary", "unique"];

/// `NORMAL_MAX_TOP_TARGETS`: see `per_target_reset_type`.
pub const NORMAL_MAX_TOP_TARGETS: usize = 1;

/// The reset type a per-target goal is rolled with. A deliberate hardcoded exception to
/// "never branch on a reset type" (user decision, 2026-12-02; docs/strategy.md): with at most
/// one target at the top grade `normal`, otherwise `advanced`.
pub fn per_target_reset_type(top_targets: usize) -> &'static str {
    if top_targets <= NORMAL_MAX_TOP_TARGETS { "normal" } else { "advanced" }
}

/// The identical-result reroll is modelled only where a reset rerolls this many lines
/// (`REROLL_FREE_LINES`; user decision, 2026-12-08; docs/domain.md §3.3). A name for that
/// decision, not a dial: `roll_repeats` is written for one free line.
pub const REROLL_FREE_LINES: usize = 1;

/// Cost multiplier per (reset type, currency) during the 반값 이벤트 (`EVENT_MULTIPLIER`).
pub const EVENT_MULTIPLIER: [(&str, &str, f64); 3] =
    [("normal", "fame", 0.5), ("advanced", "fame", 0.5), ("advanced", "meso", 1.0)];

/// Options the TUI offers as targets, in list order (user decision, 2026-12-02: the stat,
/// HP/MP and other options nobody aims for are left out). Keyed by `option_key`; every key
/// must exist in the CSVs. Mirrors `TARGET_OPTIONS` in `ability/config.py`, which also
/// limits the stage tables' lock choices.
pub const TARGET_OPTIONS: [&str; 11] = [
    "boss_damage",
    "abnormal_status_damage",
    "passive_skill_level",
    "cooldown_skip",
    "buff_duration",
    "crit_rate",
    "attack",
    "magic_attack",
    "item_drop_rate",
    "meso_rate",
    "normal_damage",
];

/// Largest exchange rate the TUI accepts (만 of the base currency per 1만 of another).
pub const MAX_RATE: usize = 100_000;

/// Meso value of one unit of each currency, used only to rank strategies (`MESO_VALUE`).
/// The TUI asks for the rate (default: this table) when a reset charges several currencies.
pub const MESO_VALUE: [(&str, f64); 2] = [("meso", 1.0), ("fame", 400.0)];

// Display text only.
pub const GRADE_NAMES: [(&str, &str); 4] =
    [("rare", "레어"), ("epic", "에픽"), ("unique", "유니크"), ("legendary", "레전드리")];
pub const RESET_TYPE_NAMES: [(&str, &str); 2] = [("normal", "재설정"), ("advanced", "고급 재설정")];
pub const CURRENCY_NAMES: [(&str, &str); 2] = [("fame", "명성치"), ("meso", "메소")];
/// Per currency: unit, power of ten, decimals. Whole units, rounded up (user decision
/// 2026-12-04), as in the README.
pub const UNITS: [(&str, &str, i32, usize); 2] = [("fame", "만", 4, 0), ("meso", "억", 8, 0)];

/// The value paired with `key` in one of the tables above.
pub fn lookup<T: Copy>(table: &[(&str, T)], key: &str) -> T {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v).unwrap_or_else(|| panic!("no entry for {key:?}"))
}
