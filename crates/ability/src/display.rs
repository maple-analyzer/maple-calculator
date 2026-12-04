//! What the TUI prints: the setup box, the board, the summary, the "이번에 뜨면" table and the
//! boxed lock choices. Formats numbers; computes nothing.

use crate::chart::Chart;
use crate::config::{self, CURRENCY_NAMES, GRADE_NAMES, RESET_TYPE_NAMES, UNITS};
use crate::guide::{Choice, Session, SingleHit};
use crate::strategy::State;
use crate::table::{Cell, Justify, Table, grid, width};
use crate::theme::{EMPHASIS, GREEN, LABEL, MAUVE, NOTE, PEACH, RED, SKY, SUBTEXT0, Style, TEXT, VALUE, YELLOW};

/// An unlocked line on a board.
pub const EMPTY_LINE: &str = "·";
const NUMBER: Style = Style::plain(TEXT);

/// Colour of an option shown at a grade (the game's colours: legendary green, unique yellow).
const GRADE_COLORS: [(&str, Style); 4] = [
    ("legendary", Style::bold(GREEN)),
    ("unique", Style::bold(YELLOW)),
    ("epic", Style::plain(MAUVE)),
    ("rare", Style::plain(SKY)),
];

/// "레전드리", "유니크".
pub fn grade_text(grade: &str) -> String {
    config::lookup(&GRADE_NAMES, grade).to_string()
}

/// `left · right` per row, the dots in one column; a row without `right` is `left` alone.
pub fn dotted(rows: &[(String, Option<String>)]) -> Vec<String> {
    let left_width = rows.iter().filter(|(_, r)| r.is_some()).map(|(l, _)| width(l)).max().unwrap_or(0);
    rows.iter()
        .map(|(left, right)| match right {
            Some(right) => format!("{left}{} · {right}", " ".repeat(left_width.saturating_sub(width(left)))),
            None => left.clone(),
        })
        .collect()
}

pub fn grade_style(grade: &str) -> Style {
    config::lookup(&GRADE_COLORS, grade)
}

/// Digits with thousands separators.
fn grouped(digits: &str) -> String {
    let (int, frac) = digits.split_once('.').map_or((digits, None), |(i, f)| (i, Some(f)));
    let mut out = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if let Some(frac) = frac {
        out.push('.');
        out.push_str(frac);
    }
    out
}

/// One currency amount in its unit, e.g. 41,234 fame -> "4.1만".
fn amount(value: f64, currency: &str) -> String {
    let (unit, power, decimals) = UNITS
        .iter()
        .find(|(c, ..)| *c == currency)
        .map(|(_, u, p, d)| (*u, *p, *d))
        .unwrap_or_else(|| panic!("no display unit for {currency:?}"));
    let scaled = round_up(value / 10f64.powi(power), decimals);
    format!("{}{unit}", grouped(&format!("{scaled:.decimals$}")))
}

/// Rounding goes to the player's worse side: costs and reset counts up, chances down.
fn round_up(value: f64, decimals: usize) -> f64 {
    round_with(value, decimals, f64::ceil)
}

fn round_down(value: f64, decimals: usize) -> f64 {
    round_with(value, decimals, f64::floor)
}

/// `value` rounded at `decimals` by `direction`, except that a value within float noise of a
/// shown step stays on it (5.0000000001 -> 5, not 5.1).
fn round_with(value: f64, decimals: usize, direction: fn(f64) -> f64) -> f64 {
    let scale = 10f64.powi(decimals as i32);
    let steps = value * scale;
    let nearest = steps.round();
    (if (steps - nearest).abs() < 1e-6 { nearest } else { direction(steps) }) / scale
}

/// The currency columns of a remaining-spend row, joined as `fame/meso`; the trailing reset count is
/// left out.
pub fn money(session: &Session, values: &[f64], sign: &str) -> String {
    session
        .chart()
        .currencies()
        .iter()
        .zip(values)
        .map(|(c, v)| format!("{sign}{}", amount(*v, c)))
        .collect::<Vec<_>>()
        .join("/")
}

/// Like `money`, each amount followed by its currency's name: "3,177.4만 명성치 / 123.91억 메소".
pub fn money_named(session: &Session, values: &[f64], sign: &str) -> String {
    session
        .chart()
        .currencies()
        .iter()
        .zip(values)
        .map(|(c, v)| format!("{sign}{} {}", amount(*v, c), config::lookup(&CURRENCY_NAMES, c)))
        .collect::<Vec<_>>()
        .join(" / ")
}

/// The currency names in `money` order, for a column header: "명성치/메소".
pub fn currency_names(session: &Session) -> String {
    session.chart().currencies().iter().map(|c| config::lookup(&CURRENCY_NAMES, c)).collect::<Vec<_>>().join("/")
}

/// The reset-count column of a remaining-spend row.
pub fn resets(values: &[f64]) -> String {
    format!("{}회", grouped(&format!("{:.0}", round_up(values.last().copied().unwrap_or(0.0), 0))))
}

/// A probability in percent with three significant digits (at least two decimals), so a
/// tiny chance still shows its size: 0.7722%, 0.0000123%.
pub fn percent(p: f64) -> String {
    let pct = p * 100.0;
    if pct <= 0.0 {
        return "0%".into();
    }
    let decimals = (2 - pct.log10().floor() as i32).max(2) as usize;
    format!("{:.decimals$}%", round_down(pct, decimals))
}

/// "명성치 1만 = 500만 메소": an exchange rate as the player types it, both sides in 만.
pub fn rate_text(currency: &str, meso_value: f64) -> String {
    format!(
        "{} 1만 = {}만 {}",
        config::lookup(&CURRENCY_NAMES, currency),
        grouped(&format!("{meso_value}")),
        config::lookup(&CURRENCY_NAMES, Chart::base_currency())
    )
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
    let texts = dotted(&view.targets.iter().map(|(name, g)| (name.clone(), g.map(grade_text))).collect::<Vec<_>>());
    for (i, ((_, grade), text)) in view.targets.iter().zip(texts).enumerate() {
        let label = if i == 0 { "목표 옵션" } else { "" };
        let style = grade.map_or(Style::bold(TEXT), grade_style);
        rows.push(vec![Cell::new(label, LABEL), Cell::new(text, style)]);
    }
    if let Some(reset) = view.reset_type {
        rows.push(vec![Cell::new("재설정 종류", LABEL), Cell::new(config::lookup(&RESET_TYPE_NAMES, reset), VALUE)]);
    }
    if let Some(event) = view.event {
        let text = if event { "O" } else { "X" };
        rows.push(vec![Cell::new("반값 이벤트", LABEL), Cell::new(text, VALUE)]);
    }
    for (i, (currency, value)) in view.rates.iter().enumerate() {
        let label = if i == 0 { "추천 기준 환산" } else { "" };
        rows.push(vec![Cell::new(label, LABEL), Cell::new(rate_text(currency, *value), VALUE)]);
    }
    if rows.is_empty() {
        return Vec::new();
    }
    Table { title: "목표".into(), headers: None, justify: vec![Justify::Left, Justify::Left], rows }.render()
}

pub fn session_view(session: &Session) -> SetupView {
    SetupView {
        targets: session.names.iter().cloned().zip(session.goal.grades.iter().map(|g| Some(*g))).collect(),
        reset_type: Some(session.goal.reset_type()),
        event: Some(session.goal.event),
        rates: session.goal.rates.clone(),
    }
}

/// One cell per line: the locked target in its grade colour, or a dim dot.
fn board_cell(session: &Session, s: &State, line: usize) -> Cell {
    match s.on_line(line) {
        Some(t) => Cell::new(session.names[t].clone(), grade_style(session.goal.grades[t])),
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
                Mark::Target(t) => Cell::new(session.names[t].clone(), grade_style(session.goal.grades[t])),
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
    let currencies = session.chart().currencies();
    let amounts: Vec<String> = currencies.iter().zip(mean).map(|(c, v)| amount(*v, c)).collect();
    let amount_width = amounts.iter().map(|a| width(a)).max().unwrap_or(0);
    let mut rows: Vec<(Cell, Cell)> = currencies
        .iter()
        .zip(&amounts)
        .enumerate()
        .map(|(i, (c, a))| {
            let label = if i == 0 { "남은 기대 비용" } else { "" };
            let pad = " ".repeat(amount_width - width(a));
            let text = format!("{pad}{a} {}", config::lookup(&CURRENCY_NAMES, c));
            (Cell::new(label, LABEL), Cell::new(text, EMPHASIS))
        })
        .collect();
    rows.push((Cell::new("남은 재설정", LABEL), Cell::new(resets(mean), NUMBER)));
    rows.push((Cell::new("이번 1회로 완성될 확률", LABEL), Cell::new(percent(session.completion(s)), NUMBER)));
    grid(&rows)
}

/// The policy's pick after one new hit, as the lines it leaves locked: "2·3번 잠금",
/// "3번만 잠금", "모두 풀기".
fn advice(s: &State, hit: &SingleHit) -> Cell {
    if hit.completes {
        return Cell::new("완성", Style::bold(GREEN));
    }
    let takes = hit.best.hits().contains(&hit.hit);
    let mut offered: Vec<usize> = s.hits().iter().map(|(line, _)| *line).collect();
    offered.push(hit.hit.0);
    let text = lock_text(&offered, &hit.best, !s.is_empty());
    Cell::new(text, if takes { Style::plain(GREEN) } else { Style::plain(RED) })
}

/// The lines `kept` locks, out of the `offered` lines that could stay locked: every one
/// ("2·3번 잠금"), some ("3번만 잠금"), or none ("모두 풀기" when locks were held, else
/// "잠그지 않음").
fn lock_text(offered: &[usize], kept: &State, had_locks: bool) -> String {
    let mut lines: Vec<usize> = kept.hits().iter().map(|(line, _)| *line).collect();
    lines.sort_unstable();
    let joined = lines.iter().map(usize::to_string).collect::<Vec<_>>().join("·");
    if lines.is_empty() {
        (if had_locks { "모두 풀기" } else { "잠그지 않음" }).to_string()
    } else if lines.len() == offered.len() {
        format!("{joined}번 잠금")
    } else {
        format!("{joined}번만 잠금")
    }
}

/// "2번 줄 해제" for the locks `s` holds that `best` drops, or `None`.
fn released(s: &State, best: &State) -> Option<String> {
    let lines: Vec<String> = s.minus(best).hits().iter().map(|(line, _)| format!("{line}번")).collect();
    (!lines.is_empty()).then(|| format!("{} 줄 해제", lines.join(", ")))
}

/// When even a reset that shows nothing new should release a lock, the state on display is
/// not worth keeping: say so, with what is left after releasing and after keeping it.
pub fn release_notice(session: &Session, s: &State) -> Option<String> {
    let (_, best) = session.no_hit(s)?;
    let what = released(s, &best)?;
    Some(format!(
        "지금 상태는 잠가 두는 것보다 풀어 두는 게 나아요. 추천: {what} → 남은 비용 {} (그대로 두면 {})",
        money_named(session, session.mean(&best), ""),
        money_named(session, session.mean(s), ""),
    ))
}

/// For the outcome with no new target, then every outcome that shows one: its odds, what the
/// optimal policy does, and what is left to pay after doing it (which may release a lock).
pub fn single_hit_table(session: &Session, s: &State) -> Vec<String> {
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    if let Some((p, best)) = session.no_hit(s) {
        let offered: Vec<usize> = s.hits().iter().map(|(line, _)| *line).collect();
        let advice = match released(s, &best) {
            Some(_) => Cell::new(lock_text(&offered, &best, true), Style::bold(PEACH)),
            None => Cell::new("그대로", Style::plain(TEXT)),
        };
        rows.push(vec![
            Cell::new("—", LABEL),
            Cell::new("목표 옵션 안 뜸", NOTE),
            Cell::new(percent(p), NUMBER),
            advice,
            Cell::new(money(session, session.mean(&best), ""), NUMBER),
        ]);
    }
    rows.extend(session.single_hits(s).into_iter().map(|hit| {
        let (line, t) = hit.hit;
        let cost = if hit.completes { "—".to_string() } else { money(session, session.mean(&hit.best), "") };
        vec![
            Cell::new(format!("{line}번 줄"), LABEL),
            Cell::new(session.names[t].clone(), grade_style(session.goal.grades[t])),
            Cell::new(percent(hit.p), NUMBER),
            advice(s, &hit),
            Cell::new(cost, NUMBER),
        ]
    }));
    Table {
        title: "이번에 뜨면".into(),
        headers: Some(vec![
            "줄".into(),
            "뜬 옵션".into(),
            "확률".into(),
            "추천".into(),
            format!("추천대로 하면 남은 비용 ({})", currency_names(session)),
        ]),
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
            let side = [if choice.best { "★ 추천".to_string() } else { String::new() }, cost, count];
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
/// "남은 비용    3,177.4만 명성치 / 123.91억 메소".
fn aligned_sides(session: &Session, choices: &[Choice]) -> Vec<[String; 2]> {
    let currencies = session.chart().currencies();
    let n = currencies.len();
    // per choice: each currency's mean, then the reset mean
    let cells: Vec<Vec<String>> = choices
        .iter()
        .map(|choice| {
            let mean = session.mean(&choice.lock);
            let mut row: Vec<String> = currencies.iter().zip(mean).map(|(c, v)| amount(*v, c)).collect();
            row.push(resets(mean));
            row
        })
        .collect();
    let widths: Vec<usize> = (0..=n).map(|i| cells.iter().map(|row| width(&row[i])).max().unwrap_or(0)).collect();
    let right = |row: &[String], i: usize| format!("{}{}", " ".repeat(widths[i] - width(&row[i])), row[i]);
    let labels = ["남은 비용", "남은 재설정"];
    let label_width = labels.iter().map(|l| width(l)).max().unwrap_or(0);
    let label = |l: &str| format!("{l}{}", " ".repeat(label_width - width(l)));
    cells
        .iter()
        .map(|row| {
            let means: Vec<String> = (0..n)
                .map(|i| format!("{} {}", right(row, i), config::lookup(&CURRENCY_NAMES, currencies[i])))
                .collect();
            [format!("{} {}", label(labels[0]), means.join(" / ")), format!("{} {}", label(labels[1]), right(row, n))]
        })
        .collect()
}
