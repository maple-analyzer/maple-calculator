//! What the player chose to look at, mirrored from `ability/config.py`. Not game data: game
//! numbers live only in data/*.csv (see `data`).

/// The ability grade whose resets are priced (`ABILITY_GRADE`).
pub const ABILITY_GRADE: &str = "legendary";

/// Minimum grades a player can ask of one target, highest first (`MINIMUM_GRADES`).
/// The lower one means "this grade or better".
pub const MINIMUM_GRADES: [&str; 2] = ["legendary", "unique"];

/// `NORMAL_MAX_TOP_TARGETS`: see `per_target_reset_type`.
pub const NORMAL_MAX_TOP_TARGETS: usize = 1;

/// The reset type a per-target goal is rolled with. A deliberate hardcoded exception to
/// "never branch on a reset type" (user decision, 2026-12-02; docs/strategy.md): with at most
/// one target at the top grade `normal`, otherwise `advanced`.
pub fn per_target_reset_type(top_targets: usize) -> &'static str {
    if top_targets <= NORMAL_MAX_TOP_TARGETS { "normal" } else { "advanced" }
}

/// Cost multiplier per (reset type, currency) during the 반값 이벤트 (`EVENT_MULTIPLIER`).
pub const EVENT_MULTIPLIER: [(&str, &str, f64); 3] =
    [("normal", "fame", 0.5), ("advanced", "fame", 0.5), ("advanced", "meso", 1.0)];

/// Meso value of one unit of each currency, used only to rank strategies (`MESO_VALUE`).
pub const MESO_VALUE: [(&str, f64); 2] = [("meso", 1.0), ("fame", 500.0)];

// Display text only.
pub const GRADE_NAMES: [(&str, &str); 4] =
    [("rare", "레어"), ("epic", "에픽"), ("unique", "유니크"), ("legendary", "레전드리")];
pub const RESET_TYPE_NAMES: [(&str, &str); 2] = [("normal", "재설정"), ("advanced", "고급 재설정")];
pub const CURRENCY_NAMES: [(&str, &str); 2] = [("fame", "명성치"), ("meso", "메소")];
/// Per currency: unit, power of ten, decimals. Finer than the README's, since a remaining
/// cost can be a few thousand fame.
pub const UNITS: [(&str, &str, i32, usize); 2] = [("fame", "만", 4, 1), ("meso", "억", 8, 2)];

/// The value paired with `key` in one of the tables above.
pub fn lookup<T: Copy>(table: &[(&str, T)], key: &str) -> T {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v).unwrap_or_else(|| panic!("no entry for {key:?}"))
}
