//! Interactive front end: item info once, then any state -> expectation and best next move.
//!
//! List questions: j/k move, l or Enter answers, h goes back. Number questions (free item
//! counts) are typed: Enter answers, Esc goes back. Lists the player usually picks from the
//! top end (level, scroll kind, bonus) are shown highest first.

use std::collections::HashMap;
use std::io;

use crate::display::{print_policy_grid, print_report};
use jh::config::{ItemConfig, MAX_FREE_ITEMS, kind_labels};
use jh::data;
use jh::report::{SolvedItem, build_report};
use maple_tui::prompt::{self, Answer};
use maple_tui::table::{Cell, grid, width};
use maple_tui::theme::{NOTE, paint};

/// One answer. Each step stores the variant its options carry.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Value {
    Text(&'static str),
    Number(usize),
    Flag(bool),
}

type Answers = HashMap<&'static str, Value>;
type Options = Vec<(String, Value)>; // (label shown, value stored)

#[derive(Clone, Copy)]
struct Step {
    key: &'static str,
    message: &'static str,
    options: Option<fn(&Answers) -> Options>, // None: typed number
}

fn text(answers: &Answers, key: &str) -> &'static str {
    match answers[key] {
        Value::Text(value) => value,
        other => panic!("{key} holds {other:?}, not text"),
    }
}

fn number(answers: &Answers, key: &str) -> usize {
    match answers[key] {
        Value::Number(value) => value,
        other => panic!("{key} holds {other:?}, not a number"),
    }
}

fn flag(answers: &Answers, key: &str) -> bool {
    match answers[key] {
        Value::Flag(value) => value,
        other => panic!("{key} holds {other:?}, not a flag"),
    }
}

fn on_off(_answers: &Answers) -> Options {
    // O first: upgrading is usually done only during fever and half-price events.
    vec![("O".into(), Value::Flag(true)), ("X".into(), Value::Flag(false))]
}

fn bonus_points(cap_key: &str) -> Options {
    (0..=data::bonus_cap(cap_key) as usize).rev().map(|value| (format!("{value}%p"), Value::Number(value))).collect()
}

fn n_slots(answers: &Answers) -> usize {
    data::load_part(text(answers, "part")).n_slots
}

fn steps() -> Vec<Step> {
    vec![
        Step {
            key: "part",
            message: "부위",
            options: Some(|_| data::part_names().into_iter().map(|name| (name.into(), Value::Text(name))).collect()),
        },
        Step {
            key: "level",
            message: "아이템 레벨",
            options: Some(|a| {
                let part = data::load_part(text(a, "part"));
                let levels = data::levels(&part);
                levels.into_iter().rev().map(|lv| (lv.to_string(), Value::Number(lv as usize))).collect()
            }),
        },
        Step {
            key: "kind",
            message: "주문서",
            options: Some(|_| {
                kind_labels().into_iter().rev().map(|label| (format!("{label}작"), Value::Text(label))).collect()
            }),
        },
        Step { key: "fever", message: "피버 타임", options: Some(on_off) },
        Step { key: "half", message: "반값 이벤트", options: Some(on_off) },
        Step {
            key: "ark",
            message: "초기화 주문서",
            options: Some(|_| {
                vec![("이노센트".into(), Value::Flag(false)), ("아크 이노센트".into(), Value::Flag(true))]
            }),
        },
        Step { key: "dexterity", message: "성향 손재주 보너스", options: Some(|_| bonus_points("dexterity")) },
        Step { key: "guild", message: "강화의 달인 보너스", options: Some(|_| bonus_points("guild")) },
        Step { key: "free_whites", message: "무료 순백 몇 장", options: None },
        Step { key: "free_innocents", message: "무료 이노 몇 장", options: None },
        Step {
            key: "succ",
            message: "현재 성공 횟수",
            options: Some(|a| (0..=n_slots(a)).map(|s| (format!("{s}성공"), Value::Number(s))).collect()),
        },
        Step {
            key: "fail",
            message: "현재 실패 횟수",
            options: Some(|a| {
                let slots = n_slots(a);
                let top = slots - number(a, "succ");
                (0..=top).map(|f| (format!("{f}실패 (남은 강화 횟수 {})", top - f), Value::Number(f))).collect()
            }),
        },
    ]
}

/// Widest step message, so answered lines line their values up like the result header.
fn label_width(steps: &[Step]) -> usize {
    steps.iter().map(|step| width(step.message)).max().unwrap_or(0)
}

/// Ask one step with its current answer preselected; `Back` on h/Esc. The message is padded
/// to `align` cells.
fn ask_step(step: &Step, answers: &Answers, align: usize, erase: bool, back: bool) -> io::Result<Answer<Value>> {
    let message = format!("{}{}", step.message, " ".repeat(align.saturating_sub(width(step.message))));
    let current = answers.get(step.key).copied();
    let Some(options_for) = step.options else {
        let default = match current {
            Some(Value::Number(value)) => value,
            _ => 0,
        };
        return Ok(match prompt::number(&message, default, MAX_FREE_ITEMS, "장", erase)? {
            Answer::Value(value) => Answer::Value(Value::Number(value)),
            Answer::Back => Answer::Back,
        });
    };
    let options = options_for(answers);
    let default = options.iter().position(|(_, value)| Some(*value) == current).unwrap_or(0);
    prompt::select(&message, &options, default, erase, back)
}

/// Ask `steps` in order, filling `answers`. Earlier answers become the defaults.
fn run_form(steps: &[Step], answers: &mut Answers) -> io::Result<()> {
    let align = label_width(steps);
    let mut index = 0;
    while index < steps.len() {
        match ask_step(&steps[index], answers, align, false, index > 0)? {
            Answer::Back => {
                prompt::erase_previous_line()?;
                index -= 1;
            }
            Answer::Value(value) => {
                answers.insert(steps[index].key, value);
                index += 1;
            }
        }
    }
    Ok(())
}

fn answer_label(step: &Step, answers: &Answers) -> String {
    let value = answers[step.key];
    match step.options {
        None => format!("{}장", number(answers, step.key)),
        Some(options_for) => {
            options_for(answers).into_iter().find(|(_, v)| *v == value).map(|(label, _)| label).unwrap_or_default()
        }
    }
}

/// What the edit list holds: a step (index into `steps`) to change, or the 계산 row.
#[derive(Clone, Copy, PartialEq)]
enum EditRow {
    Step(usize),
    Compute,
}

/// Show every answer (item and state); pick one to change, then 계산.
///
/// Returns true on 계산. h on the list cancels: every change made here is undone.
/// Prompts erase themselves, so the result above stays clean.
fn edit_form(steps: &[Step], answers: &mut Answers) -> io::Result<bool> {
    let original = answers.clone();
    let align = label_width(steps);
    // The state is what changes most often.
    let mut last = EditRow::Step(steps.iter().position(|s| s.key == "succ").unwrap_or(0));
    loop {
        let cells: Vec<_> =
            steps.iter().map(|step| (Cell::bare(step.message), Cell::bare(answer_label(step, answers)))).collect();
        let mut rows: Vec<(String, EditRow)> =
            grid(&cells).into_iter().zip((0..steps.len()).map(EditRow::Step)).collect();
        rows.push(("계산".into(), EditRow::Compute));
        let default = rows.iter().position(|(_, row)| *row == last).unwrap_or(0);

        let picked = match prompt::select("입력값 수정 (h: 취소)", &rows, default, true, true)? {
            Answer::Value(EditRow::Compute) => return Ok(true),
            Answer::Back => {
                *answers = original;
                return Ok(false);
            }
            Answer::Value(EditRow::Step(index)) => index,
        };
        last = EditRow::Step(picked);
        let step = &steps[picked];
        if let Answer::Value(value) = ask_step(step, answers, align, true, true)? {
            answers.insert(step.key, value);
        }
        // A changed answer can invalidate a later one, e.g. 6 failures, then successes
        // raised to 4 on 8 slots. Re-ask until it fits.
        for later in steps {
            let Some(options_for) = later.options else {
                continue;
            };
            while !options_for(answers).iter().any(|(_, v)| *v == answers[later.key]) {
                if let Answer::Value(value) = ask_step(later, answers, align, true, true)? {
                    answers.insert(later.key, value);
                }
            }
        }
    }
}

fn config(answers: &Answers) -> ItemConfig {
    ItemConfig {
        part: text(answers, "part"),
        level: number(answers, "level") as u32,
        kind: text(answers, "kind"),
        fever: flag(answers, "fever"),
        half: flag(answers, "half"),
        ark: flag(answers, "ark"),
        bonus: (number(answers, "dexterity") + number(answers, "guild")) as u32,
        free_whites: number(answers, "free_whites"),
        free_innocents: number(answers, "free_innocents"),
    }
}

#[derive(Clone, Copy)]
enum Next {
    Edit,
    Restart,
    Quit,
}

fn session() -> io::Result<()> {
    let steps = steps();
    let mut answers = Answers::new(); // h/Esc reuses answers; a new item starts empty
    run_form(&steps, &mut answers)?;
    let mut solved = SolvedItem::new(config(&answers)); // re-solved only when the item changes
    loop {
        let item_config = config(&answers);
        if solved.config != item_config {
            solved = SolvedItem::new(item_config);
        }
        let report = build_report(&solved, (number(&answers, "succ"), number(&answers, "fail")));
        prompt::clear_screen()?; // only the latest result stays on screen
        print_report(&report);
        print_policy_grid(&report);
        println!();

        let menu = vec![
            ("입력값 수정".to_string(), Next::Edit),
            ("처음부터 다시 입력".to_string(), Next::Restart),
            ("종료".to_string(), Next::Quit),
        ];
        loop {
            let Answer::Value(choice) = prompt::select("다음", &menu, 0, true, false)? else {
                continue; // h is disabled here, so this never happens
            };
            match choice {
                Next::Quit => return Ok(()),
                Next::Restart => {
                    prompt::clear_screen()?;
                    answers.clear();
                    run_form(&steps, &mut answers)?;
                    break;
                }
                Next::Edit => {
                    if edit_form(&steps, &mut answers)? {
                        break;
                    }
                    // a cancelled edit: keep the current result and ask again
                }
            }
        }
    }
}

pub fn run() -> io::Result<()> {
    match session() {
        Err(err) if prompt::is_interrupt(&err) => {
            println!("{}", paint("종료", NOTE));
            Ok(())
        }
        result => result,
    }
}
