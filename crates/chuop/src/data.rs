//! Game numbers from data/*.csv, embedded into the binary. Nothing in the code restates them.
//!
//! The CSVs are simple (no quotes, no embedded commas), so they are split by hand.
//! `str::lines` also strips a trailing '\r', so a CRLF checkout parses the same.

/// One CSV row as (column header, cell) pairs, in file order.
type Row = Vec<(&'static str, &'static str)>;

fn csv_text(name: &str) -> &'static str {
    match name {
        "options.csv" => include_str!("../data/options.csv"),
        "values.csv" => include_str!("../data/values.csv"),
        "tiers.csv" => include_str!("../data/tiers.csv"),
        "rules.csv" => include_str!("../data/rules.csv"),
        _ => panic!("no embedded CSV named {name:?}"),
    }
}

fn read_rows(name: &str) -> Vec<Row> {
    let mut lines = csv_text(name).lines().filter(|line| !line.trim().is_empty());
    let header: Vec<&'static str> = lines.next().unwrap_or_default().split(',').collect();
    lines.map(|line| header.iter().copied().zip(line.split(',')).collect()).collect()
}

fn field(row: &Row, key: &str) -> &'static str {
    row.iter()
        .find(|(header, _)| *header == key)
        .map(|(_, cell)| *cell)
        .unwrap_or_else(|| panic!("CSV row has no column {key:?}"))
}

/// The row of `file` whose `key_col` cell is `wanted`.
fn find_row(file: &str, key_col: &str, wanted: &str) -> Row {
    read_rows(file)
        .into_iter()
        .find(|row| field(row, key_col) == wanted)
        .unwrap_or_else(|| panic!("{file} has no row with {key_col}={wanted:?}"))
}

/// How an option behaves on one item kind (a `weapon` / `armor` cell of options.csv).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Behaviour {
    /// Worth `per_tier * tier` to each of its components.
    Scored {
        per_tier: i64,
    },
    /// Value not modelled: it can be a required option, otherwise it is junk.
    TierOnly,
    Junk,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameOption {
    pub key: &'static str,
    pub name: &'static str,
    pub components: Vec<&'static str>,
    pub behaviour: Behaviour,
}

/// The options an item of `kind` (an options.csv column: "weapon" / "armor") and `level`
/// can roll, in file order.
pub fn options(kind: &str, level: u32) -> Vec<GameOption> {
    let level_row = find_row("values.csv", "level", &level.to_string());
    read_rows("options.csv")
        .iter()
        .filter_map(|row| {
            let behaviour = match field(row, kind) {
                "" => return None,
                "junk" => Behaviour::Junk,
                "tier_only" => Behaviour::TierOnly,
                cell => {
                    // A number, or the values.csv column holding the number for this level.
                    let per_tier = cell.parse().unwrap_or_else(|_| field(&level_row, cell).parse().expect("per-tier"));
                    Behaviour::Scored { per_tier }
                }
            };
            let components = field(row, "components").split('|').filter(|key| !key.is_empty()).collect();
            Some(GameOption { key: field(row, "option_key"), name: field(row, "option_ko"), components, behaviour })
        })
        .collect()
}

/// What one tier of the 최대 HP option gives on an item of `level`. Only shown, never computed with.
pub fn max_hp_per_tier(level: u32) -> i64 {
    field(&find_row("values.csv", "level", &level.to_string()), "max_hp").parse().expect("max_hp")
}

/// Item levels, in file order (ascending).
pub fn levels() -> Vec<u32> {
    read_rows("values.csv").iter().map(|row| field(row, "level").parse().expect("level")).collect()
}

/// A flame item or the reset: what one use rolls and what it costs.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub key: &'static str,
    pub name: &'static str,
    /// Players' abbreviation, for narrow table headers ("검환불").
    pub short: &'static str,
    /// Counting word shown after a number of uses ("개" / "회").
    pub unit: &'static str,
    /// (tier, percent), ascending, zero-percent tiers left out. Percents sum to 100.
    pub tiers: Vec<(i64, u64)>,
    pub meso_per_use: Option<u64>,
}

pub fn sources() -> Vec<Source> {
    read_rows("tiers.csv")
        .iter()
        .map(|row| {
            // Tier columns are the ones headed t<number>.
            let all_tiers: Vec<(i64, u64)> = row
                .iter()
                .filter_map(|(header, cell)| {
                    let tier = header.strip_prefix('t')?.parse().ok()?;
                    Some((tier, cell.parse().expect("integer tier percent")))
                })
                .collect();
            let key = field(row, "source_key");
            assert_eq!(all_tiers.iter().map(|(_, pct)| pct).sum::<u64>(), PERCENT, "{key}: tier percents");
            let meso = field(row, "meso_per_use");
            Source {
                key,
                name: field(row, "source_ko"),
                short: field(row, "short_ko"),
                unit: field(row, "unit"),
                tiers: all_tiers.into_iter().filter(|(_, pct)| *pct > 0).collect(),
                meso_per_use: (!meso.is_empty()).then(|| meso.parse().expect("meso_per_use")),
            }
        })
        .collect()
}

/// What the tier percents of one source add up to.
pub const PERCENT: u64 = 100;

/// Every tier any source can roll, ascending.
pub fn tier_range() -> Vec<i64> {
    let mut tiers: Vec<i64> = sources().iter().flat_map(|source| source.tiers.iter().map(|(tier, _)| *tier)).collect();
    tiers.sort_unstable();
    tiers.dedup();
    tiers
}

/// How many options one use puts on the item.
pub fn options_per_use() -> usize {
    field(&find_row("rules.csv", "key", "options_per_use"), "value").parse().expect("options_per_use")
}
