//! What the TUI prints: the setup box, the board, the summary, the "이번에 뜨면" table and the
//! boxed lock choices. Formats numbers; computes nothing.

use crate::config::{self, CURRENCY_NAMES, GRADE_NAMES, MESO_VALUE, RESET_TYPE_NAMES, UNITS};
use crate::guide::{Choice, Session, SingleHit};
use crate::strategy::State;
use crate::table::{Cell, Justify, Table, grid, width};
use crate::theme::{EMPHASIS, GREEN, LABEL, NOTE, PEACH, RED, SKY, Style, TEXT, VALUE, YELLOW, paint};

/// An unlocked line on a board.
pub const EMPTY_LINE: &str = "·";
const NUMBER: Style = Style::plain(TEXT);

/// Colour of an option shown at a grade (the game's colours: legendary green, unique yellow).
const GRADE_COLORS: [(&str, Style); 4] = [
    ("legendary", Style::bold(GREEN)),
    ("unique", Style::bold(YELLOW)),
    ("epic", Style::plain(crate::theme::MAUVE)),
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
    let scaled = value / 10f64.powi(power);
    format!("{}{unit}", grouped(&format!("{scaled:.decimals$}")))
}

/// The currency columns of a spread row, joined as `fame/meso`; the trailing reset count is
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

/// The reset-count column of a spread row.
pub fn resets(values: &[f64]) -> String {
    format!("{}회", grouped(&format!("{:.0}", values.last().copied().unwrap_or(0.0))))
}

/// A probability in percent with three significant digits (at least two decimals), so a
/// tiny chance still shows its size: 0.7722%, 0.0000123%.
pub fn percent(p: f64) -> String {
    let pct = p * 100.0;
    if pct <= 0.0 {
        return "0%".into();
    }
    let decimals = (2 - pct.log10().floor() as i32).max(2) as usize;
    format!("{pct:.decimals$}%")
}

/// A plain amount in Korean units: 5,000,000 -> "500만", 120,000,000 -> "1.2억".
fn korean_amount(value: f64) -> String {
    let trim = |s: String| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if value >= 1e8 {
        format!("{}억", grouped(&trim(format!("{:.2}", value / 1e8))))
    } else if value >= 1e4 {
        format!("{}만", grouped(&trim(format!("{:.2}", value / 1e4))))
    } else {
        grouped(&format!("{value:.0}"))
    }
}

/// "비용은 명성치/메소 순 · 추천은 명성치 10,000 = 500만 메소로 환산한 합이 가장 낮은 선택"
/// for a multi-currency reset. The amount is one display unit of the currency (만 for fame).
pub fn currency_note(session: &Session) -> String {
    let currencies = session.chart().currencies();
    let names: Vec<&str> = currencies.iter().map(|c| config::lookup(&CURRENCY_NAMES, c)).collect();
    if currencies.len() < 2 {
        return format!("비용은 {}", names.join("/"));
    }
    let base = MESO_VALUE.iter().find(|(_, v)| *v == 1.0).map(|(c, _)| *c).expect("a base currency");
    let rates: Vec<String> = currencies
        .iter()
        .filter(|c| **c != base)
        .map(|c| {
            let unit = 10f64.powi(UNITS.iter().find(|(u, ..)| u == c).map_or(0, |(_, _, power, _)| *power));
            let rate = config::lookup(&MESO_VALUE, c);
            format!(
                "{} {} = {} {}",
                config::lookup(&CURRENCY_NAMES, c),
                grouped(&format!("{unit:.0}")),
                korean_amount(unit * rate),
                config::lookup(&CURRENCY_NAMES, base)
            )
        })
        .collect();
    format!("비용은 {} 순 · 추천은 {}로 환산한 합이 가장 낮은 선택", names.join("/"), rates.join(", "))
}

/// What the setup screens know so far.
pub struct SetupView {
    /// (option name, grade if known).
    pub targets: Vec<(String, Option<&'static str>)>,
    pub reset_type: Option<&'static str>,
    pub event: Option<bool>,
}

pub fn setup_box(view: &SetupView) -> Vec<String> {
    let mut rows = Vec::new();
    let texts = dotted(&view.targets.iter().map(|(name, g)| (name.clone(), g.map(grade_text))).collect::<Vec<_>>());
    for (i, ((_, grade), text)) in view.targets.iter().zip(texts).enumerate() {
        let label = if i == 0 { "목표 옵션" } else { "" };
        let style = grade.map_or(VALUE, grade_style);
        rows.push(vec![Cell::new(label, LABEL), Cell::new(text, style)]);
    }
    if let Some(reset) = view.reset_type {
        rows.push(vec![Cell::new("재설정 종류", LABEL), Cell::new(config::lookup(&RESET_TYPE_NAMES, reset), VALUE)]);
    }
    if let Some(event) = view.event {
        let text = if event { "O" } else { "X" };
        rows.push(vec![Cell::new("반값 이벤트", LABEL), Cell::new(text, VALUE)]);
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
    }
}

/// One cell per line: the locked target in its grade colour, or a dim dot.
fn board_cell(session: &Session, s: &State, line: usize) -> Cell {
    match s.on_line(line) {
        Some(t) => Cell::new(session.names[t].clone(), grade_style(session.goal.grades[t])),
        None => Cell::new(EMPTY_LINE, NOTE),
    }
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
    let std = session.std(s);
    let rows = [
        (Cell::new("남은 기대 비용", LABEL), Cell::new(money(session, mean, ""), EMPHASIS)),
        (Cell::new("표준편차", LABEL), Cell::new(money(session, std, "±"), NUMBER)),
        (Cell::new("남은 재설정", LABEL), Cell::new(format!("{} (±{})", resets(mean), resets(std)), NUMBER)),
        (Cell::new("이번 1회로 완성될 확률", LABEL), Cell::new(percent(session.completion(s)), NUMBER)),
    ];
    let mut lines = grid(&rows);
    lines.push(paint(&currency_note(session), NOTE));
    lines
}

/// The policy's pick after one new hit, in words: lock, pass, and any lock released.
fn advice(s: &State, hit: &SingleHit) -> Cell {
    if hit.completes {
        return Cell::new("완성", Style::bold(GREEN));
    }
    let takes = hit.best.hits().contains(&hit.hit);
    let mut text = if takes { "잠금".to_string() } else { "넘김".to_string() };
    if let Some(release) = released(s, &hit.best) {
        text.push_str(&format!(" · {release}"));
    }
    Cell::new(text, if takes { Style::plain(GREEN) } else { Style::plain(RED) })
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
        money(session, session.mean(&best), ""),
        money(session, session.mean(s), ""),
    ))
}

/// For the outcome with no new target, then every outcome that shows one: its odds, what the
/// optimal policy does, and what is left to pay after doing it (which may release a lock).
pub fn single_hit_table(session: &Session, s: &State) -> Vec<String> {
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    if let Some((p, best)) = session.no_hit(s) {
        let advice = match released(s, &best) {
            Some(text) => Cell::new(text, Style::bold(PEACH)),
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
            "추천대로 하면 남은 비용".into(),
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
    choices
        .iter()
        .map(|choice| {
            let mean = session.mean(&choice.lock);
            let std = session.std(&choice.lock);
            let side = [
                if choice.best { "★ 추천".to_string() } else { String::new() },
                format!("남은 비용 {} ({})", money(session, mean, ""), money(session, std, "±")),
                format!("남은 재설정 {} (±{})", resets(mean), resets(std)),
            ];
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
