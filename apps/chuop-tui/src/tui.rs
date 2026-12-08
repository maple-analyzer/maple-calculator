//! Interactive front end: the goal once, then the result, then edit / save the figures / restart.
//!
//! The form flow is `maple_tui::form`, shared with jh. Decimal questions (weights, target)
//! are typed. Lists the player usually picks from the top end (level, tier) are shown
//! highest first.

use std::io;

use crate::display::print_report;
use crate::save::write_chart;
use chuop::chart::charts;
use chuop::config::{COMPONENTS, DEFAULT_ATTACK_TIER, Goal, Kind, default_weight, weight_components};
use chuop::data;
use chuop::fixed::Milli;
use chuop::report::{Report, build_report};
use chuop::view;
use maple_tui::form::{self, Form, Input, Screen, Step};
use maple_tui::prompt;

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

type Answers = form::Answers<Value>;
type Options = form::Options<Value>; // (label shown, value stored)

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

fn tiers(choices: Vec<(String, i64)>) -> Options {
    choices.into_iter().map(|(label, tier)| (label, Value::Tier(Some(tier)))).collect()
}

fn list(options: fn(&Answers) -> Options) -> Input<Value> {
    Input::Select { options, preselected: None }
}

/// A typed weight or target; its default (0 unless config says otherwise) until answered.
fn typed_decimal() -> Input<Value> {
    Input::Typed {
        ask: |message, answers, key, erase| {
            Ok(prompt::decimal(message, &decimal(answers, key), Milli::parse, erase)?.map(Value::Decimal))
        },
        label: |answers, key| decimal(answers, key).to_string(),
    }
}

fn steps() -> Vec<Step<Value>> {
    let mut steps = vec![
        Step::new(
            "kind",
            view::KIND,
            list(|_| Kind::ALL.into_iter().map(|k| (view::kind_label(k).into(), Value::Kind(k))).collect()),
        ),
        Step::new(
            "level",
            view::LEVEL,
            list(|_| data::levels().into_iter().rev().map(|lv| (lv.to_string(), Value::Level(lv))).collect()),
        ),
        Step::new(
            "demon_avenger",
            view::DEMON_AVENGER,
            list(|_| {
                view::DEMON_AVENGER_CHOICES.into_iter().map(|(label, on)| (label.into(), Value::Flag(on))).collect()
            }),
        ),
        Step::new(
            "attack_tier",
            view::attack_tier_label(),
            Input::Select {
                options: |_| tiers(view::attack_tier_choices()),
                preselected: Some(Value::Tier(Some(DEFAULT_ATTACK_TIER))),
            },
        )
        .when(|a, _| kind(a) == Kind::Weapon),
        Step::new(
            "hp_tier",
            view::HP_TIER,
            list(|a| {
                let mut options = tiers(view::hp_tier_choices(level(a)));
                options.push((view::ANY_TIER.into(), Value::Tier(None)));
                options
            }),
        )
        .when(|a, _| flag(a, "demon_avenger")),
    ];
    for component in COMPONENTS {
        steps.push(
            Step::new(component, view::weight_label(view::component_unit(component)), typed_decimal())
                .when(|a, key| weight_components(kind(a), level(a)).contains(&key)),
        );
    }
    steps.push(
        Step::new("target", view::TARGET, typed_decimal())
            .when(|a, _| weights(a).iter().any(|(_, weight)| !weight.is_zero())),
    );
    steps
}

fn weights(answers: &Answers) -> Vec<(&'static str, Milli)> {
    weight_components(kind(answers), level(answers))
        .into_iter()
        .map(|component| (component, decimal(answers, component)))
        .collect()
}

fn goal(answers: &Answers) -> Goal {
    let (kind, demon_avenger) = (kind(answers), flag(answers, "demon_avenger"));
    // A tier step that was never asked has no answer to read.
    let attack_tier = if kind == Kind::Weapon { tier(answers, "attack_tier") } else { None };
    let hp_tier = if demon_avenger { tier(answers, "hp_tier") } else { None };
    Goal::new(kind, level(answers), demon_avenger, attack_tier, hp_tier, weights(answers), decimal(answers, "target"))
}

/// The result screen; it keeps the report last shown for the menu item that saves its figures.
struct ResultScreen {
    report: Option<Report>,
}

impl Screen<Value> for ResultScreen {
    fn show(&mut self, answers: &Answers) {
        let report = build_report(goal(answers));
        print_report(&report);
        self.report = Some(report);
    }

    fn actions(&self) -> Vec<String> {
        vec![view::SAVE_CHARTS.to_string()]
    }

    fn act(&mut self, _index: usize) -> String {
        let report = self.report.as_ref().expect("the menu opens after a result is shown");
        let charts = charts(report);
        if charts.is_empty() {
            return view::NO_CHARTS.to_string();
        }
        // A failed save is not worth losing the answers over: say so and stay.
        match charts.iter().map(write_chart).collect::<Result<Vec<_>, _>>() {
            Ok(paths) => view::charts_saved(&paths),
            Err((path, error)) => view::charts_not_saved(&path, &error.to_string()),
        }
    }
}

pub fn run() -> io::Result<()> {
    // The target is what changes most often.
    let form = Form { steps: steps(), focus: "target" };
    form::run(&form, &mut ResultScreen { report: None })
}
