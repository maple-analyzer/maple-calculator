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

#[derive(Debug, Clone)]
pub struct Part {
    pub name: &'static str,
    pub n_slots: usize,
    pub cost_file: &'static str,
}

pub fn part_names() -> Vec<&'static str> {
    read_rows("parts.csv").iter().map(|row| field(row, "부위")).collect()
}

pub fn load_part(name: &str) -> Part {
    read_rows("parts.csv")
        .iter()
        .find(|row| field(row, "부위") == name)
        .map(|row| Part {
            name: field(row, "부위"),
            n_slots: field(row, "강화횟수").parse().expect("강화횟수"),
            cost_file: field(row, "비용표"),
        })
        .unwrap_or_else(|| panic!("unknown part {name:?}; known: {:?}", part_names()))
}

/// Scroll label (e.g. "30%") -> base success probability, from prob.csv, in column order.
pub fn success_rates(fever: bool) -> Vec<(&'static str, f64)> {
    let wanted = if fever { "O" } else { "X" };
    let rows = read_rows("prob.csv");
    let row = rows
        .iter()
        .find(|row| field(row, "이벤트") == wanted)
        .unwrap_or_else(|| panic!("prob.csv has no row for 이벤트={wanted}"));
    row.iter().filter(|(label, _)| *label != "이벤트").map(|(label, value)| (*label, parse_percent(value))).collect()
}

/// Scroll label -> traces per attempt for this part at this item level.
pub fn scroll_costs(part: &Part, level: u32) -> Vec<(&'static str, f64)> {
    let rows = read_rows(part.cost_file);
    let row = rows
        .iter()
        .find(|row| field(row, "레벨").parse::<u32>() == Ok(level))
        .unwrap_or_else(|| panic!("level {level} is not in {}", part.cost_file));
    row.iter()
        .filter(|(label, _)| *label != "레벨")
        .map(|(label, value)| (*label, value.parse().expect("cost cell")))
        .collect()
}

pub fn levels(part: &Part) -> Vec<u32> {
    read_rows(part.cost_file).iter().map(|row| field(row, "레벨").parse().expect("레벨")).collect()
}

/// Largest success-rate bonus in percentage points for `key` ("dexterity" / "guild").
pub fn bonus_cap(key: &str) -> u32 {
    read_rows("bonuses.csv")
        .iter()
        .find(|row| field(row, "key") == key)
        .map(|row| field(row, "최대").parse().expect("최대"))
        .unwrap_or_else(|| panic!("bonuses.csv has no key {key:?}"))
}

pub fn bonus_cap_total() -> u32 {
    read_rows("bonuses.csv").iter().map(|row| field(row, "최대").parse::<u32>().expect("최대")).sum()
}

/// Traces per use for `key` ("white" / "innocent" / "ark_innocent").
pub fn special_cost(key: &str) -> f64 {
    read_rows("special_scrolls.csv")
        .iter()
        .find(|row| field(row, "key") == key)
        .map(|row| field(row, "흔적").parse().expect("흔적"))
        .unwrap_or_else(|| panic!("special_scrolls.csv has no key {key:?}"))
}

/// Value of `label` in a (label, value) list as returned above.
pub fn lookup(pairs: &[(&'static str, f64)], label: &str) -> f64 {
    pairs
        .iter()
        .find(|(name, _)| *name == label)
        .map(|(_, value)| *value)
        .unwrap_or_else(|| panic!("no column {label:?}"))
}
