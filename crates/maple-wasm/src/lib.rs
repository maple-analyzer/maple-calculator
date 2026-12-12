//! The calculators as one WebAssembly module, for the website.
//!
//! `<name>_page` modules are what the pages call: the questions and the result screen, every
//! word and number already written by that calculator's `view` and `format` modules.
//!
//! The `*_dump` functions here are the check (`just wasm-check`): everything a result screen
//! shows as text, run natively (`examples/sweep.rs`) and in wasm (`check.mjs`); the two outputs
//! must be equal byte for byte.
//!
//! A panic in wasm is a trap without a message, so arguments are checked here and a bad one
//! comes back as `Err(text)`, which JavaScript sees as a thrown string.

pub mod ability_page;
pub mod chuop_page;
pub mod field;
pub mod hexa_page;
pub mod scroll_page;
pub mod starforce_page;

use std::fmt::Write as _;

use wasm_bindgen::prelude::wasm_bindgen;

use ability::guide::{self as ability_guide, Session};
use chuop::config::{Kind, weight_components};
use scroll::config::{ItemConfig, MAX_FREE_ITEMS, kind_labels};
use scroll::report::SolvedItem;

// --- 주문의 흔적 -----------------------------------------------------------------------------

/// The `&'static str` in `known` equal to `text`: a string from JavaScript cannot be stored
/// in a config, the crate's own copy can.
fn known_text(known: &[&'static str], text: &str, what: &str) -> Result<&'static str, String> {
    known.iter().copied().find(|item| *item == text).ok_or_else(|| scroll::view::not_among(what, text, known))
}

#[allow(clippy::too_many_arguments)]
fn scroll_config(
    part: &str,
    level: u32,
    kind: &str,
    fever: bool,
    half: bool,
    ark: bool,
    bonus: u32,
    free_whites: usize,
    free_innocents: usize,
) -> Result<ItemConfig, String> {
    let part = known_text(&scroll::data::part_names(), part, scroll::view::PART)?;
    let levels = scroll::data::levels(&scroll::data::load_part(part));
    if !levels.contains(&level) {
        return Err(scroll::view::bad_level(level, &levels));
    }
    let kind = known_text(&kind_labels(), kind, scroll::view::KIND)?;
    let cap = scroll::data::bonus_cap_total();
    if bonus > cap {
        return Err(scroll::view::bad_bonus(bonus, cap));
    }
    if free_whites > MAX_FREE_ITEMS || free_innocents > MAX_FREE_ITEMS {
        return Err(scroll::view::too_many_free_items(MAX_FREE_ITEMS));
    }
    Ok(ItemConfig { part, level, kind, fever, half, ark, bonus, free_whites, free_innocents })
}

fn scroll_text(item: &SolvedItem, succ: usize, fail: usize) -> Result<String, String> {
    use scroll::format::num;
    let n_slots = item.solution.params.n_slots;
    if succ + fail > n_slots {
        return Err(format!("{succ}성공 {fail}실패: 강화 횟수 {n_slots}회를 넘음"));
    }
    let report = scroll::report::build_report(item, (succ, fail));
    let params = &report.params;
    let mut out = String::new();
    let cfg = &report.config;
    let _ = writeln!(
        out,
        "scroll {} Lv.{} {} fever={} half={} ark={} bonus={} free={}/{} state={succ}/{fail}",
        cfg.part, cfg.level, cfg.kind, cfg.fever, cfg.half, cfg.ark, cfg.bonus, cfg.free_whites, cfg.free_innocents
    );
    let _ = writeln!(
        out,
        "slots={n_slots} rate={:.0}% scroll={} white={} innocent={}",
        params.success_rate * 100.0,
        num(params.scroll_cost),
        num(params.white_cost),
        num(params.innocent_cost)
    );
    let _ = writeln!(out, "start={} current={}", num(report.start_total), num(report.current_total));
    let parts: Vec<String> = report.current_components.0.iter().map(|value| format!("{value:.2}")).collect();
    let _ = writeln!(out, "components={}", parts.join(" "));
    let mut options = report.options.clone();
    options.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (action, total) in options {
        let _ = writeln!(out, "option {action:?} {} +{}", num(total), num(total - report.current_total));
    }
    for fail in 0..=n_slots {
        let row: Vec<String> = (0..=n_slots)
            .map(|succ| report.policy.get(&(succ, fail)).map_or("-".to_string(), |action| format!("{action:?}")))
            .collect();
        let _ = writeln!(out, "policy {fail}: {}", row.join(" "));
    }
    Ok(out)
}

/// Everything the 주문의 흔적 result screen shows for one item and state.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn scroll_dump(
    part: &str,
    level: u32,
    kind: &str,
    fever: bool,
    half: bool,
    ark: bool,
    bonus: u32,
    free_whites: usize,
    free_innocents: usize,
    succ: usize,
    fail: usize,
) -> Result<String, String> {
    let config = scroll_config(part, level, kind, fever, half, ark, bonus, free_whites, free_innocents)?;
    scroll_text(&SolvedItem::new(config), succ, fail)
}

// --- 추가옵션 --------------------------------------------------------------------------------

/// Everything the 추가옵션 result screen shows, then the curve file and the figures. `args` is the
/// space-separated `key=value` list `chuop::export` reads, e.g.
/// `kind=armor level=160 str=1 attack=3 target=120`.
#[wasm_bindgen]
pub fn chuop_dump(args: &str) -> Result<String, String> {
    use chuop::format::{meso, meso_eok, num, percent};
    let args: Vec<String> = args.split_whitespace().map(str::to_string).collect();
    let (goal, _path) = chuop::export::parse_args(&args)?;
    let report = chuop::report::build_report(goal);
    let goal = &report.goal;

    let mut out = format!("chuop {}\n", args.join(" "));
    for row in chuop::view::header(&report) {
        let _ = writeln!(out, "{}: {}", row.label, row.value);
    }
    for entry in &report.sources {
        let chance = entry.chance(goal.target);
        let uses = chance.expected_uses();
        let cost = uses.and_then(|uses| entry.cost(uses)).map(meso);
        let _ = writeln!(
            out,
            "source {} {} uses={} cost={}",
            entry.source.key,
            percent(chance),
            uses.map_or("-".to_string(), |uses| num(uses as u128)),
            cost.unwrap_or("-".to_string())
        );
    }
    for &target in &report.nearby {
        let _ = write!(out, "nearby {target}");
        for entry in &report.sources {
            let chance = entry.chance(target);
            let uses = chance.shown_uses();
            let cost = uses.and_then(|uses| entry.cost(uses)).map(meso_eok);
            let _ = write!(
                out,
                " | {} {}",
                uses.map_or("-".to_string(), |uses| num(uses as u128)),
                cost.unwrap_or("-".to_string())
            );
        }
        out.push('\n');
    }
    out.push_str(&chuop::export::curve_csv(&report));
    for chart in chuop::chart::charts(&report) {
        let _ = writeln!(out, "chart {} {}", chart.name, chart.title);
        out.push_str(&chart.svg);
    }
    Ok(out)
}

// --- 어빌리티 --------------------------------------------------------------------------------

/// The solved goal for comma-separated `option_key`s and grades ("boss_damage,crit_rate,attack",
/// "unique,unique,legendary"), in the order the TUI shows it. `Ok(None)`: the grades cannot
/// all be placed on one ability.
fn ability_session(targets: &str, grades: &str, event: bool) -> Result<Option<Session>, String> {
    let chart = ability_guide::option_chart();
    let count = chart.line_grade.len();
    let keys: Vec<&str> = targets.split(',').collect();
    let grade_texts: Vec<&str> = grades.split(',').collect();
    if keys.len() != count || grade_texts.len() != count {
        return Err(format!("목표 옵션과 등급은 {count}개씩"));
    }
    let offered = ability_guide::target_choices(&chart);
    let mut indices = Vec::new();
    let mut chosen = Vec::new();
    for (key, grade) in keys.iter().zip(&grade_texts) {
        let option = offered
            .iter()
            .copied()
            .find(|&option| chart.keys[option] == *key)
            .ok_or(format!("{key}: 목표로 고를 수 없는 옵션"))?;
        if indices.contains(&option) {
            return Err(format!("{key}: 두 번 고름"));
        }
        let choices = ability_guide::grade_choices(&chart, option);
        let grade = known_text(&choices, grade, "등급")?;
        indices.push(option);
        chosen.push(grade);
    }
    let goal = ability_guide::Goal {
        floors: vec![None; indices.len()],
        targets: indices,
        grades: chosen,
        event,
        rates: Vec::new(),
    }
    .ordered(&chart);
    Ok(Session::new(goal))
}

fn ability_text(session: &Session) -> String {
    use ability::format::{money, percent, resets, worth_releasing};
    let mut out = String::new();
    let mut states = session.problem.states.clone();
    states.sort();
    for state in states.iter().filter(|state| !session.problem.terminal(state)) {
        let mean = session.mean(state);
        let _ = writeln!(
            out,
            "state {:?} value={:.10e} {} {} complete={} multi={}",
            state.hits(),
            session.solution.value[state],
            money(session, mean),
            resets(mean),
            percent(session.completion(state)),
            percent(session.multi_hit_mass(state)),
        );
        if let Some(best) = worth_releasing(session, state) {
            let _ = writeln!(out, "  release -> {:?}", best.hits());
        }
        for hit in session.single_hits(state) {
            let after = if hit.completes { "done".to_string() } else { money(session, session.mean(&hit.best)) };
            let _ = writeln!(out, "  hit {:?} {} -> {:?} {after}", hit.hit, percent(hit.p), hit.best.hits());
        }
    }
    out
}

/// Everything the 어빌리티 screens can show for one goal: every lock state's remaining cost,
/// odds and advice.
#[wasm_bindgen]
pub fn ability_dump(targets: &str, grades: &str, event: bool) -> Result<String, String> {
    let head = format!("ability {targets} {grades} event={event}\n");
    Ok(match ability_session(targets, grades, event)? {
        Some(session) => {
            let goal = &session.goal;
            let order =
                format!("order {} | {} | {}\n", session.names.join(","), goal.grades.join(","), goal.reset_type());
            head + &order + &ability_text(&session)
        }
        None => head + "unsolvable\n",
    })
}

/// Solve one goal and return its number of lock states: the slow part alone, for timing.
#[wasm_bindgen]
pub fn ability_solve(targets: &str, grades: &str, event: bool) -> Result<usize, String> {
    Ok(ability_session(targets, grades, event)?.map_or(0, |session| session.problem.states.len()))
}

// --- The sweep -------------------------------------------------------------------------------

/// How many parts `sweep` has.
#[wasm_bindgen]
pub fn sweep_parts() -> usize {
    5
}

/// Dumps over a broad set of inputs, enumerated from the game data. Part 0 is 주흔작,
/// 1 추가옵션, 2 어빌리티, 3 헥사스탯, 4 놀긍작. Native and wasm must return the same text.
#[wasm_bindgen]
pub fn sweep(part: usize) -> String {
    match part {
        0 => sweep_scroll(),
        1 => sweep_chuop(),
        2 => sweep_ability(),
        3 => hexa_page::sweep(),
        4 => sweep_chaos(),
        _ => panic!("sweep has {} parts", sweep_parts()),
    }
}

/// Everything a 주문서 result screen shows, as text.
fn scroll_report_text(report: &scroll_page::ScrollReport) -> String {
    let mut out = String::new();
    for row in &report.header {
        let _ = writeln!(out, "{}: {}", row.label, row.value);
    }
    let _ = writeln!(out, "{}", report.summary_title);
    for row in &report.summary {
        let _ = writeln!(out, "{} = {}{}", row.label, row.value, if row.emphasis { " *" } else { "" });
    }
    let _ = writeln!(out, "{}{}", report.options_title, report.complete);
    for row in &report.options {
        let _ = writeln!(out, "option {} {} {} {} {}", row.action, row.label, row.total, row.versus, row.available);
    }
    let _ = writeln!(out, "{}", report.policy_title);
    for row in report.policy.chunks(report.policy_size) {
        let cells: Vec<String> = row.iter().map(|cell| format!("{}:{}", cell.action, cell.text)).collect();
        let _ = writeln!(out, "policy {}", cells.join(" "));
    }
    for row in &report.legend {
        let _ = writeln!(out, "legend {} {} {}", row.action, row.mark, row.meaning);
    }
    let _ = writeln!(out, "note {}", report.note);
    out
}

fn sweep_chaos() -> String {
    let mut out = String::new();
    for part in scroll::data::part_names().into_iter().filter(|part| scroll::data::load_part(part).chaos) {
        let n_slots = scroll::data::load_part(part).n_slots;
        // (weights as typed, target)
        for (weights, target) in [
            ("str=1 attack=3", "60"),
            ("str=1 attack=3", "100"),
            ("str=1 dex=0.1 attack=4", "90.5"),
            ("int=1 magic=3.5", "75"),
            ("str=1 attack=3", "500"),
            ("", "50"),
        ] {
            for (half, ark, whites, innocents) in [(false, false, 0, 0), (true, true, 2, 1)] {
                let mut answers = format!(
                    "method=chaos\npart={part}\nhalf={half}\nark={ark}\ntrace_price=1,234\n\
                     free_whites={whites}\nfree_innocents={innocents}\ntarget={target}\n"
                );
                for weight in weights.split_whitespace() {
                    answers.push_str(weight);
                    answers.push('\n');
                }
                let _ = writeln!(
                    out,
                    "chaos {part} {weights} target={target} half={half} ark={ark} free={whites}/{innocents}"
                );
                let item = match scroll_page::ScrollItem::new(&answers) {
                    Ok(item) => item,
                    Err(error) => {
                        let _ = writeln!(out, "error {error}");
                        continue;
                    }
                };
                for (succ, fail, score) in
                    [(0, 0, "0"), (1, 1, "7"), (n_slots / 2, 1, "12.5"), (n_slots - 1, 1, "30"), (2, 0, "99")]
                {
                    match item.report(succ, fail, score) {
                        Ok(report) => out.push_str(&scroll_report_text(&report)),
                        Err(error) => {
                            let _ = writeln!(out, "state error {error}");
                        }
                    }
                }
            }
        }
    }
    out
}

fn sweep_scroll() -> String {
    let mut out = String::new();
    let cap = scroll::data::bonus_cap_total();
    for part in scroll::data::part_names() {
        for level in scroll::data::levels(&scroll::data::load_part(part)) {
            for kind in kind_labels() {
                // (fever, half, ark, bonus, free whites, free innocents)
                for (fever, half, ark, bonus, whites, innocents) in [
                    (false, false, false, 0, 0, 0),
                    (true, true, false, cap, 0, 0),
                    (true, false, true, cap / 2, 2, 1),
                    (false, true, true, 1, 0, 3),
                ] {
                    let config = scroll_config(part, level, kind, fever, half, ark, bonus, whites, innocents)
                        .expect("enumerated from the data");
                    let item = SolvedItem::new(config);
                    let n_slots = item.solution.params.n_slots;
                    for (succ, fail) in [(0, 0), (1, 1), (n_slots / 2, n_slots - n_slots / 2), (n_slots - 1, 0)] {
                        out.push_str(&scroll_text(&item, succ, fail).expect("a state inside the slots"));
                    }
                }
            }
        }
    }
    out
}

fn sweep_chuop() -> String {
    let mut out = String::new();
    for kind in Kind::ALL {
        for level in chuop::data::levels() {
            let components = weight_components(kind, level);
            // The first stat and the first attack-like component, when this item scores them.
            let extra: Vec<String> = components
                .into_iter()
                .filter(|key| ["str", "attack"].contains(key))
                .zip(["1", "3.5"])
                .map(|(key, weight)| format!(" {key}={weight}"))
                .collect();
            for demon_avenger in [false, true] {
                let job = if demon_avenger { " demon_avenger=1 hp_tier=5" } else { "" };
                for target in ["0", "30", "77.5", "120", "160", "240"] {
                    let args = format!("kind={} level={level}{job}{} target={target}", kind.key(), extra.concat());
                    out.push_str(&chuop_dump(&args).expect("enumerated from the data"));
                }
            }
        }
    }
    out
}

/// Every goal the 어빌리티 screens accept, as (option keys, grades), both comma-separated.
fn ability_goals() -> Vec<(String, String)> {
    let chart = ability_guide::option_chart();
    let offered = ability_guide::target_choices(&chart);
    let mut goals = Vec::new();
    for a in 0..offered.len() {
        for b in a + 1..offered.len() {
            for c in b + 1..offered.len() {
                let triple = [offered[a], offered[b], offered[c]];
                let keys = triple.map(|option| chart.keys[option].as_str()).join(",");
                let choices = triple.map(|option| ability_guide::grade_choices(&chart, option));
                for first in &choices[0] {
                    for second in &choices[1] {
                        for third in &choices[2] {
                            goals.push((keys.clone(), [*first, *second, *third].join(",")));
                        }
                    }
                }
            }
        }
    }
    goals
}

/// `ability_goals` for the timing run, one `keys grades` per line.
#[wasm_bindgen]
pub fn ability_goal_list() -> String {
    ability_goals().into_iter().map(|(keys, grades)| format!("{keys} {grades}\n")).collect()
}

fn sweep_ability() -> String {
    // Every seventh goal, the event on for every other one of those.
    let mut out = String::new();
    for (index, (keys, grades)) in ability_goals().into_iter().enumerate().filter(|(index, _)| index % 7 == 0) {
        out.push_str(&ability_dump(&keys, &grades, index % 2 == 0).expect("enumerated from the data"));
    }
    out
}
