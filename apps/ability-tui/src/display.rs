//! What the TUI prints: the setup box, the board, the summary, the "이번에 뜨면" table and the
//! boxed lock choices. Formats numbers; computes nothing.

use ability::config;
use ability::format::rate_text;
use ability::guide::{Choice, Session};
use ability::strategy::State;
use ability::view::{self, Advice, EMPTY_LINE};
use maple_tui::table::{Cell, Justify, Table, grid, width};
use maple_tui::theme::{EMPHASIS, GREEN, LABEL, MAUVE, NOTE, RED, SKY, SUBTEXT0, Style, TEXT, VALUE, YELLOW};

const NUMBER: Style = Style::plain(TEXT);

/// Colour of an option shown at a grade (the game's colours: legendary green, unique yellow).
const GRADE_COLORS: [(&str, Style); 4] = [
    ("legendary", Style::bold(GREEN)),
    ("unique", Style::bold(YELLOW)),
    ("epic", Style::plain(MAUVE)),
    ("rare", Style::plain(SKY)),
];

/// `left · right` per row, the dots in one column; a row without `right` is `left` alone.
pub fn dotted(rows: &[(String, Option<String>)]) -> Vec<String> {
    let left_width = rows.iter().filter(|(_, r)| r.is_some()).map(|(l, _)| width(l)).max().unwrap_or(0);
    rows.iter()
        .map(|(left, right)| match right {
            Some(right) => format!("{left}{}{}{right}", " ".repeat(left_width.saturating_sub(width(left))), view::DOT),
            None => left.clone(),
        })
        .collect()
}

pub fn grade_style(grade: &str) -> Style {
    config::lookup(&GRADE_COLORS, grade)
}

/// What the setup screens know so far.
pub struct SetupView {
    /// (option name, grade if known).
    pub targets: Vec<(String, Option<&'static str>)>,
    pub reset_type: Option<&'static str>,
    pub event: Option<bool>,
    /// (currency, meso value of one unit) the ranking uses, once asked.
    pub rates: Vec<(&'static str, f64)>,
}

pub fn setup_box(view: &SetupView) -> Vec<String> {
    let mut rows = Vec::new();
    let texts =
        dotted(&view.targets.iter().map(|(name, g)| (name.clone(), g.map(view::grade_text))).collect::<Vec<_>>());
    for (i, ((_, grade), text)) in view.targets.iter().zip(texts).enumerate() {
        let label = if i == 0 { view::TARGETS } else { "" };
        let style = grade.map_or(Style::bold(TEXT), grade_style);
        rows.push(vec![Cell::new(label, LABEL), Cell::new(text, style)]);
    }
    if let Some(reset) = view.reset_type {
        rows.push(vec![Cell::new(view::RESET_TYPE, LABEL), Cell::new(view::reset_type_text(reset), VALUE)]);
    }
    if let Some(event) = view.event {
        rows.push(vec![Cell::new(view::EVENT, LABEL), Cell::new(view::on_off(event), VALUE)]);
    }
    for (i, (currency, value)) in view.rates.iter().enumerate() {
        let label = if i == 0 { view::RATES } else { "" };
        rows.push(vec![Cell::new(label, LABEL), Cell::new(rate_text(currency, *value), VALUE)]);
    }
    if rows.is_empty() {
        return Vec::new();
    }
    Table { title: view::GOAL_TITLE.into(), headers: None, justify: vec![Justify::Left, Justify::Left], rows }.render()
}

pub fn session_view(session: &Session) -> SetupView {
    SetupView {
        targets: session.names.iter().cloned().zip(session.goal.grades.iter().map(|g| Some(*g))).collect(),
        reset_type: Some(session.goal.reset_type()),
        event: Some(session.goal.event),
        rates: session.goal.rates.clone(),
    }
}

/// A target's name in the colour of the grade it can show at.
fn target_cell(session: &Session, t: usize, grade: &str) -> Cell {
    Cell::new(session.names[t].clone(), grade_style(grade))
}

/// The locked target of `line`, or a dim dot.
fn board_cell(session: &Session, s: &State, line: usize) -> Cell {
    match s.on_line(line) {
        Some(t) => target_cell(session, t, session.grade_on(line, t)),
        None => Cell::new(EMPTY_LINE, NOTE),
    }
}

/// One line of a board being filled in.
#[derive(Clone, Copy)]
pub enum Mark {
    /// Holds a target (locked, or shown this reset).
    Target(usize),
    /// Answered with nothing: shown as this text.
    Nothing(&'static str),
    /// The line the question is about.
    Asking,
    /// Not asked yet.
    Pending,
}

/// A board while the player fills it in, line by line: answered lines show their answer,
/// the asked line is marked in the cursor colour.
pub fn progress_box(session: &Session, marks: &[(usize, Mark)], title: &str) -> Vec<String> {
    let rows = marks
        .iter()
        .map(|&(line, mark)| {
            let number = match mark {
                Mark::Asking => Cell::new(format!("▸ {line}"), Style::bold(MAUVE)),
                _ => Cell::new(line.to_string(), LABEL),
            };
            let value = match mark {
                Mark::Target(t) => target_cell(session, t, session.grade_on(line, t)),
                Mark::Nothing(text) => Cell::new(text, Style::plain(SUBTEXT0)),
                Mark::Asking => Cell::new("?", Style::bold(MAUVE)),
                Mark::Pending => Cell::new(EMPTY_LINE, NOTE),
            };
            vec![number, value]
        })
        .collect();
    Table { title: title.into(), headers: None, justify: vec![Justify::Right, Justify::Left], rows }.render()
}

pub fn board_box(session: &Session, s: &State, title: &str) -> Vec<String> {
    let rows = session
        .lines()
        .into_iter()
        .map(|line| vec![Cell::new(line.to_string(), LABEL), board_cell(session, s, line)])
        .collect();
    Table { title: title.into(), headers: None, justify: vec![Justify::Right, Justify::Left], rows }.render()
}

pub fn summary(session: &Session, s: &State) -> Vec<String> {
    let mean = session.mean(s);
    let costs = view::costs(session, mean);
    let amount_width = costs.iter().map(|(amount, _)| width(amount)).max().unwrap_or(0);
    let mut rows: Vec<(Cell, Cell)> = costs
        .iter()
        .enumerate()
        .map(|(i, (amount, currency))| {
            let label = if i == 0 { view::COST_LEFT } else { "" };
            let pad = " ".repeat(amount_width - width(amount));
            (Cell::new(label, LABEL), Cell::new(view::cost_text(&format!("{pad}{amount}"), currency), EMPHASIS))
        })
        .collect();
    rows.push((Cell::new(view::RESETS_LEFT, LABEL), Cell::new(view::reset_count(mean), NUMBER)));
    rows.push((Cell::new(view::COMPLETION, LABEL), Cell::new(view::completion(session, s), NUMBER)));
    grid(&rows)
}

fn advice_style(kind: Advice) -> Style {
    match kind {
        Advice::Complete => Style::bold(GREEN),
        Advice::Take => Style::plain(GREEN),
        Advice::Skip => Style::plain(RED),
    }
}

/// For the outcome with no new target, then every outcome that shows one: its odds, what the
/// optimal policy does, and what is left to pay after doing it (which may release a lock).
pub fn single_hit_table(session: &Session, s: &State) -> Vec<String> {
    let rows: Vec<Vec<Cell>> = view::single_hits(session, s)
        .into_iter()
        .map(|row| {
            vec![
                Cell::new(row.line, LABEL),
                target_cell(session, row.target, row.grade),
                Cell::new(row.chance, NUMBER),
                Cell::new(row.advice, advice_style(row.kind)),
                Cell::new(row.cost, NUMBER),
            ]
        })
        .collect();
    Table {
        title: view::HITS_TITLE.into(),
        headers: Some(view::HIT_HEADERS.map(String::from).to_vec()),
        justify: vec![Justify::Left, Justify::Left, Justify::Right, Justify::Left, Justify::Right],
        rows,
    }
    .render()
}

/// Each lock choice as plain lines (the prompt paints them): a box of the board, one row per
/// line, with the remaining cost to its right. Every box has the same width.
pub fn choice_blocks(session: &Session, choices: &[Choice]) -> Vec<Vec<String>> {
    let lines = session.lines();
    let name = |s: &State, line: usize| s.on_line(line).map_or(EMPTY_LINE.to_string(), |t| session.names[t].clone());
    let name_width = choices.iter().flat_map(|c| lines.iter().map(|&l| width(&name(&c.lock, l)))).max().unwrap_or(1);
    let line_width = lines.iter().map(|l| width(&l.to_string())).max().unwrap_or(1);
    let rule = |left: &str, mid: &str, right: &str| {
        format!("{left}{}{mid}{}{right}", "─".repeat(line_width + 2), "─".repeat(name_width + 2))
    };
    let sides = aligned_sides(session, choices);
    choices
        .iter()
        .zip(sides)
        .map(|(choice, [cost, count])| {
            let side = [if choice.best { view::RECOMMENDED.to_string() } else { String::new() }, cost, count];
            let mut block = vec![rule("┌", "┬", "┐")];
            for (r, &line) in lines.iter().enumerate() {
                let text = name(&choice.lock, line);
                let label = line.to_string();
                block.push(
                    format!(
                        "│ {}{label} │ {text}{} │  {}",
                        " ".repeat(line_width - width(&label)),
                        " ".repeat(name_width - width(&text)),
                        side.get(r).map_or("", String::as_str),
                    )
                    .trim_end()
                    .to_string(),
                );
            }
            block.push(rule("└", "┴", "┘"));
            block
        })
        .collect()
}

/// The cost and reset rows beside each choice box, every number right-aligned in its own
/// column across all boxes so they compare at a glance:
/// "남은 비용    3,178만 명성치 / 124억 메소".
fn aligned_sides(session: &Session, choices: &[Choice]) -> Vec<[String; 2]> {
    // per choice: each currency's (amount, name), then the reset count
    let costs: Vec<Vec<(String, &str)>> =
        choices.iter().map(|choice| view::costs(session, session.mean(&choice.lock))).collect();
    let n = costs.first().map_or(0, Vec::len);
    let cells: Vec<Vec<String>> = choices
        .iter()
        .zip(&costs)
        .map(|(choice, row)| {
            let mut row: Vec<String> = row.iter().map(|(amount, _)| amount.clone()).collect();
            row.push(view::reset_count(session.mean(&choice.lock)));
            row
        })
        .collect();
    let widths: Vec<usize> = (0..=n).map(|i| cells.iter().map(|row| width(&row[i])).max().unwrap_or(0)).collect();
    let right = |row: &[String], i: usize| format!("{}{}", " ".repeat(widths[i] - width(&row[i])), row[i]);
    let labels = [view::CHOICE_COST, view::CHOICE_RESETS];
    let label_width = labels.iter().map(|l| width(l)).max().unwrap_or(0);
    let label = |l: &str| format!("{l}{}", " ".repeat(label_width - width(l)));
    cells
        .iter()
        .map(|row| {
            let means: Vec<String> = (0..n).map(|i| view::cost_text(&right(row, i), costs[0][i].1)).collect();
            [
                format!("{} {}", label(labels[0]), means.join(view::COST_JOIN)),
                format!("{} {}", label(labels[1]), right(row, n)),
            ]
        })
        .collect()
}
