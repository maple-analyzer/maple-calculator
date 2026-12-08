//! Game numbers from data/*.csv, embedded into the binary. Nothing in the code restates them.
//!
//! Cells may be quoted (option names such as "STR, DEX 증가" contain commas); a doubled quote
//! inside a quoted cell is one quote. `str::lines` also strips a trailing '\r', so a CRLF
//! checkout parses the same.

/// One CSV row as (column header, cell) pairs, in file order.
pub type Row = Vec<(String, String)>;

fn csv_text(name: &str) -> &'static str {
    match name {
        "option_weight.csv" => include_str!("../data/option_weight.csv"),
        "option_probability.csv" => include_str!("../data/option_probability.csv"),
        "option_value.csv" => include_str!("../data/option_value.csv"),
        "line_grade_probability.csv" => include_str!("../data/line_grade_probability.csv"),
        "reset_cost.csv" => include_str!("../data/reset_cost.csv"),
        _ => panic!("no embedded CSV named {name:?}"),
    }
}

/// Split one CSV line into cells, honouring double quotes.
fn split_line(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => cells.push(std::mem::take(&mut cell)),
            _ => cell.push(ch),
        }
    }
    cells.push(cell);
    cells
}

/// The header and every non-blank row of `name`.
pub fn read(name: &str) -> (Vec<String>, Vec<Row>) {
    let mut lines = csv_text(name).lines().filter(|line| !line.trim().is_empty());
    let header = split_line(lines.next().unwrap_or_default());
    let rows = lines
        .map(|line| {
            let cells = split_line(line);
            assert_eq!(cells.len(), header.len(), "{name}: row {line:?} has the wrong cell count");
            header.iter().cloned().zip(cells).collect()
        })
        .collect();
    (header, rows)
}

pub fn field<'a>(row: &'a Row, key: &str) -> &'a str {
    row.iter()
        .find(|(header, _)| header == key)
        .map(|(_, cell)| cell.as_str())
        .unwrap_or_else(|| panic!("CSV row has no column {key:?}"))
}

/// A numeric cell; blank means unavailable, i.e. 0.
pub fn number(row: &Row, key: &str) -> f64 {
    let cell = field(row, key).trim();
    if cell.is_empty() { 0.0 } else { cell.parse().unwrap_or_else(|_| panic!("{key}: {cell:?} is not a number")) }
}
