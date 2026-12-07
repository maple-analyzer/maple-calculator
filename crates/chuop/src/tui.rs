//! Interactive front end: the goal once, then the result, then edit / export / restart.
//!
//! The form flow is `../jh/src/tui.rs`. List questions: j/k move, l or Enter answers, h goes
//! back. Decimal questions (weights, target) are typed: Enter answers, Esc goes back. Lists
//! the player usually picks from the top end (level, tier) are shown highest first.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use crate::config::{
    COMPONENTS, DEFAULT_ATTACK_TIER, DEMON_AVENGER_REQUIRED_LABEL, Goal, Kind, WEAPON_REQUIRED_LABEL, default_weight,
    weight_components,
};
use crate::data;
use crate::display::print_report;
use crate::export::{DEFAULT_PATH, write_curve};
use crate::fixed::Milli;
use crate::prompt::{self, Answer};
use crate::report::build_report;
use crate::table::{Cell, grid, width};
use crate::theme::{NOTE, paint};

/// One answer. Each step stores the variant its options carry.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Value {
    Kind(Kind),
    Level(u32),
    Flag(bool),
    /// Lowest accepted tier; None is 상관없음.
    Tier(Option<i64>),
    Decimal(Milli),
}

type Answers = HashMap<&'static str, Value>;
type Options = Vec<(String, Value)>; // (label shown, value stored)

enum Input {
    /// A list; the second value is preselected until the step has an answer.
    Select(fn(&Answers) -> Options, Option<Value>),
    Decimal,
}

struct Step {
    key: &'static str,
    message: String,
    /// Whether the step applies, given the answers before it.
    asked: Box<dyn Fn(&Answers) -> bool>,
    input: Input,
}

fn kind(answers: &Answers) -> Kind {
    match answers["kind"] {
        Value::Kind(value) => value,
        other => panic!("kind holds {other:?}"),
    }
}

fn level(answers: &Answers) -> u32 {
    match answers["level"] {
        Value::Level(value) => value,
        other => panic!("level holds {other:?}"),
    }
}

fn flag(answers: &Answers, key: &str) -> bool {
    match answers[key] {
        Value::Flag(value) => value,
        other => panic!("{key} holds {other:?}, not a flag"),
    }
}

fn tier(answers: &Answers, key: &str) -> Option<i64> {
    match answers[key] {
        Value::Tier(value) => value,
        other => panic!("{key} holds {other:?}, not a tier"),
    }
}

/// A typed decimal; its default (0 unless config says otherwise) while unanswered.
fn decimal(answers: &Answers, key: &str) -> Milli {
    match answers.get(key) {
        Some(Value::Decimal(value)) => *value,
        None => default_weight(key),
        Some(other) => panic!("{key} holds {other:?}, not a decimal"),
    }
}

fn tiers_down() -> Options {
    data::tier_range().into_iter().rev().map(|t| (format!("{t}단계 이상"), Value::Tier(Some(t)))).collect()
}

fn steps() -> Vec<Step> {
    let always = || Box::new(|_: &Answers| true) as Box<dyn Fn(&Answers) -> bool>;
    let mut steps = vec![
        Step {
            key: "kind",
            message: "장비 종류".into(),
            asked: always(),
            input: Input::Select(|_| Kind::ALL.into_iter().map(|k| (k.label().into(), Value::Kind(k))).collect(), None),
        },
        Step {
            key: "level",
            message: "아이템 레벨".into(),
            asked: always(),
            input: Input::Select(
                |_| data::levels().into_iter().rev().map(|lv| (lv.to_string(), Value::Level(lv))).collect(),
                None,
            ),
        },
        Step {
            key: "demon_avenger",
            message: "데몬 어벤져".into(),
            asked: always(),
            input: Input::Select(|_| vec![("X".into(), Value::Flag(false)), ("O".into(), Value::Flag(true))], None),
        },
        Step {
            key: "attack_tier",
            message: format!("{WEAPON_REQUIRED_LABEL} 단계"),
            asked: Box::new(|a| kind(a) == Kind::Weapon),
            input: Input::Select(|_| tiers_down(), Some(Value::Tier(Some(DEFAULT_ATTACK_TIER)))),
        },
        Step {
            key: "hp_tier",
            message: format!("{DEMON_AVENGER_REQUIRED_LABEL} 단계"),
            asked: Box::new(|a| flag(a, "demon_avenger")),
            input: Input::Select(
                |_| {
                    let mut options = tiers_down();
                    options.push(("상관없음".into(), Value::Tier(None)));
                    options
                },
                None,
            ),
        },
    ];
    for (component, label) in COMPONENTS {
        steps.push(Step {
            key: component,
            message: format!("{label} 환산치"),
            asked: Box::new(move |a| weight_components(kind(a), level(a)).contains(&component)),
            input: Input::Decimal,
        });
    }
    steps.push(Step {
        key: "target",
        message: "목표 환산치".into(),
        asked: Box::new(|a| weights(a).iter().any(|(_, weight)| !weight.is_zero())),
        input: Input::Decimal,
    });
    steps
}

fn weights(answers: &Answers) -> Vec<(&'static str, Milli)> {
    weight_components(kind(answers), level(answers))
        .into_iter()
        .map(|component| (component, decimal(answers, component)))
        .collect()
}

fn goal(answers: &Answers) -> Goal {
    let weights = weights(answers);
    let scored = weights.iter().any(|(_, weight)| !weight.is_zero());
    let demon_avenger = flag(answers, "demon_avenger");
    Goal {
        kind: kind(answers),
        level: level(answers),
        demon_avenger,
        attack_tier: if kind(answers) == Kind::Weapon { tier(answers, "attack_tier") } else { None },
        hp_tier: if demon_avenger { tier(answers, "hp_tier") } else { None },
        weights,
        target: if scored { decimal(answers, "target") } else { Milli::ZERO },
    }
}

/// Widest step message, so answered lines line their values up like the result header.
fn label_width(steps: &[Step]) -> usize {
    steps.iter().map(|step| width(&step.message)).max().unwrap_or(0)
}

/// Ask one step with its current answer preselected; `Back` on h/Esc. The message is padded
/// to `align` cells.
fn ask_step(step: &Step, answers: &Answers, align: usize, erase: bool, back: bool) -> io::Result<Answer<Value>> {
    let message = format!("{}{}", step.message, " ".repeat(align.saturating_sub(width(&step.message))));
    let current = answers.get(step.key).copied();
    match step.input {
        Input::Decimal => Ok(match prompt::decimal(&message, decimal(answers, step.key), erase)? {
            Answer::Value(value) => Answer::Value(Value::Decimal(value)),
            Answer::Back => Answer::Back,
        }),
        Input::Select(options_for, preselected) => {
            let options = options_for(answers);
            let wanted = current.or(preselected);
            let default = options.iter().position(|(_, value)| Some(*value) == wanted).unwrap_or(0);
            prompt::select(&message, &options, default, erase, back)
        }
    }
}

/// Ask the steps that apply, in order, filling `answers`. Earlier answers become the defaults.
fn run_form(steps: &[Step], answers: &mut Answers) -> io::Result<()> {
    let align = label_width(steps);
    let mut asked: Vec<usize> = Vec::new(); // the steps answered so far, for going back
    let mut index = 0;
    while index < steps.len() {
        if !(steps[index].asked)(answers) {
            index += 1;
            continue;
        }
        match ask_step(&steps[index], answers, align, false, !asked.is_empty())? {
            Answer::Back => {
                prompt::erase_previous_line()?;
                index = asked.pop().expect("back is offered only after an answer");
            }
            Answer::Value(value) => {
                answers.insert(steps[index].key, value);
                asked.push(index);
                index += 1;
            }
        }
    }
    Ok(())
}

fn answer_label(step: &Step, answers: &Answers) -> String {
    match step.input {
        Input::Decimal => decimal(answers, step.key).to_string(),
        Input::Select(options_for, _) => {
            let value = answers[step.key];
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

/// Show every answer that applies; pick one to change, then 계산.
///
/// Returns true on 계산. h on the list cancels: every change made here is undone.
/// Prompts erase themselves, so the result above stays clean.
fn edit_form(steps: &[Step], answers: &mut Answers) -> io::Result<bool> {
    let original = answers.clone();
    let align = label_width(steps);
    // The target is what changes most often.
    let mut last = EditRow::Step(steps.len() - 1);
    loop {
        let shown: Vec<usize> = (0..steps.len()).filter(|&index| (steps[index].asked)(answers)).collect();
        let cells: Vec<_> = shown
            .iter()
            .map(|&index| (Cell::bare(steps[index].message.clone()), Cell::bare(answer_label(&steps[index], answers))))
            .collect();
        let mut rows: Vec<(String, EditRow)> =
            grid(&cells).into_iter().zip(shown.iter().map(|&index| EditRow::Step(index))).collect();
        rows.push(("계산".into(), EditRow::Compute));
        let default = rows.iter().position(|(_, row)| *row == last).unwrap_or(rows.len() - 1);

        let picked = match prompt::select("입력값 수정 (h: 취소)", &rows, default, true, true)? {
            Answer::Value(EditRow::Compute) => return Ok(true),
            Answer::Back => {
                *answers = original;
                return Ok(false);
            }
            Answer::Value(EditRow::Step(index)) => index,
        };
        last = EditRow::Step(picked);
        if let Answer::Value(value) = ask_step(&steps[picked], answers, align, true, true)? {
            answers.insert(steps[picked].key, value);
        }
        // A changed answer can bring in a step that was never asked (무기 -> its attack tier,
        // a first weight -> the target). Ask those until every applying step has an answer.
        for later in steps {
            while (later.asked)(answers) && !answers.contains_key(later.key) {
                if let Answer::Value(value) = ask_step(later, answers, align, true, true)? {
                    answers.insert(later.key, value);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Next {
    Edit,
    Export,
    Restart,
    Quit,
}

fn session() -> io::Result<()> {
    let steps = steps();
    let mut answers = Answers::new(); // h/Esc reuses answers; a new item starts empty
    run_form(&steps, &mut answers)?;
    loop {
        let report = build_report(goal(&answers));
        prompt::clear_screen()?; // only the latest result stays on screen
        print_report(&report);
        println!();

        let menu = vec![
            ("입력값 수정".to_string(), Next::Edit),
            ("그래프용 CSV 저장".to_string(), Next::Export),
            ("처음부터 다시 입력".to_string(), Next::Restart),
            ("종료".to_string(), Next::Quit),
        ];
        loop {
            let Answer::Value(choice) = prompt::select("다음", &menu, 0, true, false)? else {
                continue; // h is disabled here, so this never happens
            };
            match choice {
                Next::Quit => return Ok(()),
                Next::Export => {
                    // A failed save is not worth losing the answers over: say so and stay.
                    let message = match write_curve(&report, Path::new(DEFAULT_PATH)) {
                        Ok(()) => format!("{DEFAULT_PATH}에 저장했어요. `just plot`으로 그림을 그려요."),
                        Err(err) => format!("{DEFAULT_PATH}에 저장하지 못했어요: {err}"),
                    };
                    println!("{}", paint(&message, NOTE));
                }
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
