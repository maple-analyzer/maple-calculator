//! Game numbers from data/*.csv, embedded into the binary. Nothing in the code restates them.
//!
//! The CSVs are simple (no quotes, no embedded commas), so they are split by hand.

/// One CSV row as (column header, cell) pairs, in file order.
type Row = Vec<(&'static str, &'static str)>;

fn read_rows(text: &'static str) -> Vec<Row> {
    let mut lines = text.lines().filter(|line| !line.trim().is_empty());
    let header: Vec<&'static str> = lines.next().unwrap_or_default().split(',').collect();
    lines.map(|line| header.iter().copied().zip(line.split(',')).collect()).collect()
}

fn field(row: &Row, key: &str) -> &'static str {
    row.iter()
        .find(|(header, _)| *header == key)
        .map(|(_, cell)| cell.trim())
        .unwrap_or_else(|| panic!("CSV row has no column {key:?}"))
}

fn number<T: std::str::FromStr>(text: &str) -> T {
    text.parse().unwrap_or_else(|_| panic!("not a number: {text:?}"))
}

#[derive(Debug, Clone)]
pub struct Tables {
    /// Chance that an attempt raises the main option, by main level (no event).
    pub main_chance: Vec<f64>,
    /// Fragments one attempt costs, by main level.
    pub fragments: Vec<u32>,
    /// Attempts in one round.
    pub attempts: usize,
    /// Attempts a round must have before it can be reset.
    pub reset_after: usize,
    /// Highest level of any option.
    pub max_level: usize,
    /// The event raises the main chance from this main level up...
    pub event_min_level: usize,
    /// ...multiplying it by this.
    pub event_factor: f64,
    /// Meso one reset costs: the form's default, which the player can change.
    pub reset_meso: u64,
}

impl Tables {
    /// The larger sub level every round that is pressed to its end reaches, whatever the main
    /// level: the subs share at least `attempts - max_level` levels. A sub goal at or below it
    /// is met by pressing on, so it is the same goal as none.
    pub fn sure_sub(&self) -> usize {
        self.attempts.saturating_sub(self.max_level).div_ceil(2)
    }

    pub fn load() -> Tables {
        let mut main_chance = Vec::new();
        let mut fragments = Vec::new();
        for (i, r) in read_rows(include_str!("../data/level.csv")).iter().enumerate() {
            assert_eq!(number::<usize>(field(r, "level")), i, "level.csv must list levels 0, 1, 2, ... in order");
            main_chance.push(number::<f64>(field(r, "main_chance_pct")) / 100.0);
            fragments.push(number(field(r, "fragments")));
        }
        let rules = read_rows(include_str!("../data/rules.csv"));
        let rule = |key: &str| -> &'static str {
            let row = rules.iter().find(|r| field(r, "key") == key).unwrap_or_else(|| panic!("no rule {key:?}"));
            field(row, "value")
        };
        let tables = Tables {
            main_chance,
            fragments,
            attempts: number(rule("attempts")),
            reset_after: number(rule("reset_after")),
            max_level: number(rule("max_level")),
            event_min_level: number(rule("event_min_level")),
            event_factor: number(rule("event_factor")),
            reset_meso: number(rule("reset_meso")),
        };
        assert_eq!(tables.main_chance.len(), tables.max_level + 1, "level.csv must list levels 0 to max_level");
        assert!(tables.attempts <= 2 * tables.max_level, "both subs must never be capped while attempts remain");
        tables
    }
}
