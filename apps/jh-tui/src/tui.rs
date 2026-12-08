//! Interactive front end: item info once, then any state -> expectation and best next move.
//!
//! The form flow (ask once, show the result, edit / restart / quit) is `maple_tui::form`.
//! Lists the player usually picks from the top end (level, scroll kind, bonus) are shown
//! highest first. Free item counts are typed.

use std::io;

use crate::display::{print_policy_grid, print_report};
use jh::config::{ItemConfig, MAX_FREE_ITEMS, kind_labels};
use jh::data;
use jh::report::{SolvedItem, build_report};
use maple_tui::form::{self, Form, Input, Screen, Step};
use maple_tui::prompt;

/// One answer. Each step stores the variant its options carry.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Value {
    Text(&'static str),
    Number(usize),
    Flag(bool),
}

type Answers = form::Answers<Value>;
type Options = form::Options<Value>; // (label shown, value stored)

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

fn list(options: fn(&Answers) -> Options) -> Input<Value> {
    Input::Select { options, preselected: None }
}

/// A typed count of free items, 0 until answered.
fn free_items() -> Input<Value> {
    Input::Typed {
        ask: |message, answers, key, erase| {
            let default = match answers.get(key) {
                Some(Value::Number(value)) => *value,
                _ => 0,
            };
            Ok(prompt::number(message, default, MAX_FREE_ITEMS, "장", erase)?.map(Value::Number))
        },
        label: |answers, key| format!("{}장", number(answers, key)),
    }
}

fn steps() -> Vec<Step<Value>> {
    vec![
        Step::new(
            "part",
            "부위",
            list(|_| data::part_names().into_iter().map(|name| (name.into(), Value::Text(name))).collect()),
        ),
        Step::new(
            "level",
            "아이템 레벨",
            list(|a| {
                let part = data::load_part(text(a, "part"));
                let levels = data::levels(&part);
                levels.into_iter().rev().map(|lv| (lv.to_string(), Value::Number(lv as usize))).collect()
            }),
        ),
        Step::new(
            "kind",
            "주문서",
            list(|_| kind_labels().into_iter().rev().map(|label| (format!("{label}작"), Value::Text(label))).collect()),
        ),
        Step::new("fever", "피버 타임", list(on_off)),
        Step::new("half", "반값 이벤트", list(on_off)),
        Step::new(
            "ark",
            "초기화 주문서",
            list(|_| vec![("이노센트".into(), Value::Flag(false)), ("아크 이노센트".into(), Value::Flag(true))]),
        ),
        Step::new("dexterity", "성향 손재주 보너스", list(|_| bonus_points("dexterity"))),
        Step::new("guild", "강화의 달인 보너스", list(|_| bonus_points("guild"))),
        Step::new("free_whites", "무료 순백 몇 장", free_items()),
        Step::new("free_innocents", "무료 이노 몇 장", free_items()),
        Step::new(
            "succ",
            "현재 성공 횟수",
            list(|a| (0..=n_slots(a)).map(|s| (format!("{s}성공"), Value::Number(s))).collect()),
        ),
        Step::new(
            "fail",
            "현재 실패 횟수",
            list(|a| {
                let slots = n_slots(a);
                let top = slots - number(a, "succ");
                (0..=top).map(|f| (format!("{f}실패 (남은 강화 횟수 {})", top - f), Value::Number(f))).collect()
            }),
        ),
    ]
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

/// The result screen. The item is re-solved only when it changes, not when only the state does.
struct ResultScreen {
    solved: Option<SolvedItem>,
}

impl Screen<Value> for ResultScreen {
    fn show(&mut self, answers: &Answers) {
        let item_config = config(answers);
        let solved = match self.solved.take() {
            Some(solved) if solved.config == item_config => solved,
            _ => SolvedItem::new(item_config),
        };
        let report = build_report(&solved, (number(answers, "succ"), number(answers, "fail")));
        print_report(&report);
        print_policy_grid(&report);
        self.solved = Some(solved);
    }
}

pub fn run() -> io::Result<()> {
    // The state is what changes most often.
    let form = Form { steps: steps(), focus: "succ" };
    form::run(&form, &mut ResultScreen { solved: None })
}
