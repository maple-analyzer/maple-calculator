//! Game numbers from data/*.csv, embedded into the binary. Nothing in the code restates them.
//!
//! The CSVs are simple (no quotes, no embedded commas), so they are split by hand.
//! `str::lines` also strips a trailing '\r', so a CRLF checkout parses the same.

/// One CSV row as (column header, cell) pairs, in file order.
type Row = Vec<(&'static str, &'static str)>;

fn csv_text(name: &str) -> &'static str {
    match name {
        "parts.csv" => include_str!("../data/parts.csv"),
        "prob.csv" => include_str!("../data/prob.csv"),
        "bonuses.csv" => include_str!("../data/bonuses.csv"),
        "special_scrolls.csv" => include_str!("../data/special_scrolls.csv"),
        "chaos.csv" => include_str!("../data/chaos.csv"),
        "chaos_gains.csv" => include_str!("../data/chaos_gains.csv"),
        "armor_required_counts.csv" => include_str!("../data/armor_required_counts.csv"),
        "glove_required_counts.csv" => include_str!("../data/glove_required_counts.csv"),
        "weapon_required_counts.csv" => include_str!("../data/weapon_required_counts.csv"),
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

fn parse_percent(text: &str) -> f64 {
    let number: f64 = text.trim().trim_end_matches('%').parse().expect("percent cell");
    number / 100.0
}

/// The row of `file` whose `key_col` cell is `wanted`.
fn find_row(file: &str, key_col: &str, wanted: &str) -> Row {
    read_rows(file)
        .into_iter()
        .find(|row| field(row, key_col) == wanted)
        .unwrap_or_else(|| panic!("{file} has no row with {key_col}={wanted:?}"))
}

/// Every (header, cell) of `row` except the key column.
fn other_columns(row: Row, key_col: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    row.into_iter().filter(move |(header, _)| *header != key_col)
}

#[derive(Debug, Clone)]
pub struct Part {
    pub n_slots: usize,
    pub cost_file: &'static str,
    /// Whether 놀긍작 is worked out for this part (the weapon is not, a user decision).
    pub chaos: bool,
}

pub fn part_names() -> Vec<&'static str> {
    read_rows("parts.csv").iter().map(|row| field(row, "부위")).collect()
}

pub fn load_part(name: &str) -> Part {
    let row = find_row("parts.csv", "부위", name);
    Part {
        n_slots: field(&row, "강화횟수").parse().expect("강화횟수"),
        cost_file: field(&row, "비용표"),
        chaos: field(&row, "놀긍작") == "O",
    }
}

/// Scroll label (e.g. "30%") -> base success probability, from prob.csv, in column order.
pub fn success_rates(fever: bool) -> Vec<(&'static str, f64)> {
    let row = find_row("prob.csv", "이벤트", if fever { "O" } else { "X" });
    other_columns(row, "이벤트").map(|(label, value)| (label, parse_percent(value))).collect()
}

/// Scroll label -> traces per attempt for this part at this item level.
pub fn scroll_costs(part: &Part, level: u32) -> Vec<(&'static str, f64)> {
    let row = find_row(part.cost_file, "레벨", &level.to_string());
    other_columns(row, "레벨").map(|(label, value)| (label, value.parse().expect("cost cell"))).collect()
}

pub fn levels(part: &Part) -> Vec<u32> {
    read_rows(part.cost_file).iter().map(|row| field(row, "레벨").parse().expect("레벨")).collect()
}

/// Largest success-rate bonus in percentage points for `key` ("dexterity" / "guild").
pub fn bonus_cap(key: &str) -> u32 {
    field(&find_row("bonuses.csv", "key", key), "최대").parse().expect("최대")
}

pub fn bonus_cap_total() -> u32 {
    read_rows("bonuses.csv").iter().map(|row| field(row, "최대").parse::<u32>().expect("최대")).sum()
}

/// Traces per use for `key` ("white" / "innocent" / "ark_innocent").
pub fn special_cost(key: &str) -> f64 {
    field(&find_row("special_scrolls.csv", "key", key), "흔적").parse().expect("흔적")
}

/// The 놀긍 row of chaos.csv: (success rate, meso per scroll).
pub fn chaos_scroll() -> (f64, f64) {
    let row = find_row("chaos.csv", "key", "chaos");
    (parse_percent(field(&row, "성공률")), field(&row, "가격").parse().expect("가격"))
}

/// What one option gains on a 놀긍 success: (amount, chance), from chaos_gains.csv.
pub fn chaos_gains() -> Vec<(usize, f64)> {
    read_rows("chaos_gains.csv")
        .iter()
        .map(|row| (field(row, "증가량").parse().expect("증가량"), parse_percent(field(row, "확률"))))
        .collect()
}

/// Value of `label` in a (label, value) list as returned above.
pub fn lookup(pairs: &[(&'static str, f64)], label: &str) -> f64 {
    pairs
        .iter()
        .find(|(name, _)| *name == label)
        .map(|(_, value)| *value)
        .unwrap_or_else(|| panic!("no column {label:?}"))
}
