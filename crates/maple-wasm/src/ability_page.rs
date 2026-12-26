//! 어빌리티 for the website: the goal questions, then one solved goal the page asks about any
//! lock state. Every word and number comes from `ability::view`.
//!
//! A lock state crosses the boundary as text, `line:target` pairs joined by commas
//! ("1:0,3:2"; empty for no locks), where `target` is a position in `AbilityGuide::targets`.

use std::iter::once;
use std::sync::OnceLock;

use wasm_bindgen::prelude::wasm_bindgen;

use ability::chart::Chart;
use ability::config::{MAX_RATE, TARGET_GRADES, per_target_reset_type};
use ability::format::{rate_text, worth_releasing};
use ability::guide::{self, Goal, Session};
use ability::strategy::State;
use ability::view::{self, Advice};

use crate::field::{Choice, Field, Pair, answer, answer_lines, parsed};

/// The option chart, read from the data tables once.
fn chart() -> &'static Chart {
    static CHART: OnceLock<Chart> = OnceLock::new();
    CHART.get_or_init(guide::option_chart)
}

/// The currencies whose rate a goal rolled with `reset_type` asks (`guide::rate_currencies`),
/// read from the data tables once per reset type.
fn rate_currencies(reset_type: &'static str) -> &'static [(&'static str, f64)] {
    type Rates = Vec<(&'static str, f64)>;
    static RATES: OnceLock<Vec<(&'static str, Rates)>> = OnceLock::new();
    let rates = RATES.get_or_init(|| {
        let mut rates: Vec<(&'static str, Rates)> = Vec::new();
        for reset_type in (0..=chart().line_grade.len()).map(per_target_reset_type) {
            if !rates.iter().any(|(known, _)| *known == reset_type) {
                rates.push((reset_type, guide::rate_currencies(reset_type)));
            }
        }
        rates
    });
    let (_, found) = rates.iter().find(|(known, _)| *known == reset_type).expect("a per-target reset type");
    found
}

/// One target slot of the goal, as far as the answers go.
#[derive(Clone, Copy, Default)]
struct Slot {
    /// One of the options offered, and not a repeat of an earlier slot.
    option: Option<usize>,
    /// A grade that option can roll.
    grade: Option<&'static str>,
    /// A value the option shows at that grade: the lowest that counts.
    floor: Option<i64>,
}

/// The key of a slot's lowest-value question. It names the option and the grade, so a value
/// picked for one does not carry over to another that happens to show the same number.
fn floor_key(chart: &Chart, slot: usize, option: usize, grade: &str) -> String {
    format!("floor{slot}_{}_{grade}", chart.keys[option])
}

/// The goal the answers describe, as far as they go: one slot per line.
fn picked(chart: &Chart, offered: &[usize], pairs: &[(&str, &str)]) -> Vec<Slot> {
    let get = |key: &str| answer(pairs, key);
    let mut slots: Vec<Slot> = Vec::new();
    for slot in 1..=chart.line_grade.len() {
        let option = get(&format!("target{slot}"))
            .and_then(|key| offered.iter().copied().find(|&option| chart.keys[option] == key))
            .filter(|option| slots.iter().all(|earlier| earlier.option != Some(*option)));
        let grade = option.and_then(|option| {
            let wanted = get(&format!("grade{slot}"))?;
            guide::grade_choices(chart, option).into_iter().find(|grade| *grade == wanted)
        });
        let floor = option.zip(grade).and_then(|(option, grade)| {
            let wanted: i64 = parsed(pairs, &floor_key(chart, slot, option, grade))?;
            guide::floor_choices(chart, option, grade).into_iter().find(|value| *value == wanted)
        });
        slots.push(Slot { option, grade, floor });
    }
    slots
}

/// The questions in order, given the answers so far as `key=value` lines. A target list
/// leaves out the options the other slots hold, so the three always differ.
#[wasm_bindgen]
pub fn ability_fields(answers: &str) -> Vec<Field> {
    let chart = chart();
    let pairs = answer_lines(answers);
    let offered = guide::target_choices(chart);
    let slots = picked(chart, &offered, &pairs);
    let mut fields = Vec::new();
    for (index, Slot { option, grade, .. }) in slots.iter().enumerate() {
        let slot = index + 1;
        let taken = |candidate: usize| {
            slots.iter().enumerate().any(|(other, held)| other != index && held.option == Some(candidate))
        };
        let choices: Vec<usize> = offered.iter().copied().filter(|&candidate| !taken(candidate)).collect();
        // Before the slot is answered its option and grade are those it will default to.
        let shown = option.unwrap_or(choices[0]);
        let grades = guide::grade_choices(chart, shown);
        let wanted = grade.unwrap_or(grades[0]);
        // Each option is written in the colour of the grade it would have here: the slot's
        // grade if it can roll that, else its own first. Each slot stands apart.
        let tone = |candidate: usize| {
            let own = guide::grade_choices(chart, candidate);
            if own.contains(&wanted) { wanted } else { own[0] }
        };
        fields.push(
            Field::list(
                &format!("target{slot}"),
                &view::target_slot(slot),
                choices.iter().map(|&candidate| {
                    Choice::new(chart.names[candidate].clone(), chart.keys[candidate].clone()).toned(tone(candidate))
                }),
            )
            .spaced_when(index > 0),
        );
        // The lowest value that counts, beside the option. An option with one value at the
        // grade has nothing to ask, but keeps the box, so every slot has the same shape.
        let values = guide::floor_choices(chart, shown, wanted);
        fields.push(
            Field::list(
                &floor_key(chart, slot, shown, wanted),
                view::FLOOR,
                values.iter().map(|&value| Choice::new(view::floor_text(value), value.to_string()).toned(wanted)),
            )
            .narrow()
            .asked_when(values.len() > 1),
        );
        fields.push(Field::pick(
            &format!("grade{slot}"),
            view::GRADE,
            grades.into_iter().map(|grade| (view::grade_text(grade), grade.to_string())),
        ));
    }
    fields.push(Field::note("goal_note", view::GOAL_NOTE));
    fields.push(
        Field::pick(
            "event",
            view::EVENT_QUESTION,
            view::EVENT_CHOICES
                .into_iter()
                .map(|(answer, meaning, on)| (view::event_choice(answer, meaning), on.to_string())),
        )
        .spaced_when(true),
    );
    // The exchange rate matters only when the reset type charges several currencies, and the
    // reset type follows from the grades. Every rate some reset type needs is shown, so the
    // form keeps its shape; those the goal's reset type does not need are not asked.
    let top = slots.iter().filter(|slot| slot.grade == Some(TARGET_GRADES[0])).count();
    let needed = rate_currencies(per_target_reset_type(top));
    let mut rates: Vec<(&'static str, f64)> = Vec::new();
    for reset_type in (0..=slots.len()).map(per_target_reset_type) {
        for &rate in rate_currencies(reset_type) {
            if !rates.iter().any(|(currency, _)| *currency == rate.0) {
                rates.push(rate);
            }
        }
    }
    for (currency, default) in rates {
        fields.push(
            Field::count(&format!("rate_{currency}"), &view::rate_question(currency), MAX_RATE, &view::rate_unit())
                .starting_at(default.round().to_string())
                .grouped()
                .asked_when(needed.iter().any(|(asked, _)| *asked == currency)),
        );
    }
    fields
}

/// One target of the goal, in display order.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct AbilityTarget {
    pub name: String,
    /// The grade's key ("legendary"), which the page colours by.
    pub grade: String,
    /// What the goal box shows, cell by cell (`view::target_cells`), so the targets line up.
    pub cells: Vec<String>,
}

#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct AbilityHit {
    pub line: String,
    pub target: usize,
    /// The grade's key the name is coloured by.
    pub grade: String,
    pub chance: String,
    pub advice: String,
    /// "complete", "take" or "skip".
    pub kind: String,
    pub cost: String,
    /// The lock state the advice leads to.
    pub state: String,
}

/// The advice to drop locks even when nothing new shows.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct AbilityRelease {
    pub lines: Vec<String>,
    pub button: String,
    pub state: String,
}

/// A row of what is left from a lock state; `emphasis` marks the rows to look at (the costs).
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct AbilitySummaryRow {
    pub label: String,
    pub value: String,
    pub emphasis: bool,
}

/// Everything shown for one lock state.
#[wasm_bindgen(getter_with_clone)]
#[derive(Default)]
pub struct AbilityBoard {
    /// Set when all targets are locked already; the rest is empty then.
    pub complete: String,
    pub summary: Vec<AbilitySummaryRow>,
    pub release: Option<AbilityRelease>,
    pub hits_title: String,
    pub hit_headers: Vec<String>,
    pub hits: Vec<AbilityHit>,
    /// Empty when two targets cannot show at once.
    pub note: String,
}

/// One lock set the player could keep after an outcome.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct AbilityLockChoice {
    pub state: String,
    /// "★ 추천" on the optimal policy's pick, else empty.
    pub badge: String,
    /// Per line: the target position locked there, or -1.
    pub targets: Vec<i32>,
    /// Per line: the grade's key that target is coloured by, "" where none is locked.
    pub grades: Vec<String>,
    pub cost_label: String,
    pub cost: String,
    pub resets_label: String,
    pub resets: String,
}

/// What follows from an outcome, by `kind`: "none" (nothing shown, nothing locked: nothing to
/// choose), "complete" (`message` says so), or "choose" (`choices`, cheapest first).
#[wasm_bindgen(getter_with_clone)]
#[derive(Default)]
pub struct AbilityOutcome {
    pub kind: String,
    pub message: String,
    pub question: String,
    pub choices: Vec<AbilityLockChoice>,
}

fn state_text(state: &State) -> String {
    state.hits().iter().map(|(line, target)| format!("{line}:{target}")).collect::<Vec<_>>().join(",")
}

/// One solved goal.
#[wasm_bindgen]
pub struct AbilityGuide {
    session: Session,
}

impl AbilityGuide {
    /// A lock state from the page. It must be one the board can hold: known lines, each target
    /// once and on a line it fits.
    fn state(&self, text: &str) -> Result<State, String> {
        let bad = || view::bad_state(text);
        let mut hits = Vec::new();
        for pair in text.split(',').filter(|pair| !pair.is_empty()) {
            let (line, target) = pair.split_once(':').ok_or_else(bad)?;
            hits.push((line.parse().map_err(|_| bad())?, target.parse().map_err(|_| bad())?));
        }
        let state = State::new(hits);
        if self.session.problem.states.contains(&state) { Ok(state) } else { Err(bad()) }
    }

    fn target_label(&self, line: usize, target: usize) -> String {
        view::target_label(&self.session.names[target], self.session.grade_on(line, target))
    }

    /// A question about one line: `none` (the empty answer) first, then each target that can
    /// stand on that line, in its grade's colour. `open` says whether a target can be picked
    /// now; one that cannot (it is on another line) stays in the list, so the list is the same
    /// whatever the board.
    fn line_field(&self, key: &str, question: &str, none: &str, line: usize, open: impl Fn(usize) -> bool) -> Field {
        let none = Choice::new(none.to_string(), String::new());
        let targets = self.session.fitting(line, |_| true);
        let target = |t: usize| {
            let grade = self.session.grade_on(line, t);
            Choice::new(self.target_label(line, t), t.to_string()).open_when(open(t)).toned(grade)
        };
        Field::list(key, question, once(none).chain(targets.into_iter().map(target)))
    }

    /// The amounts left to pay, one text per currency: "444만 명성치".
    fn cost_texts(&self, mean: &[f64]) -> Vec<String> {
        view::costs(&self.session, mean)
            .into_iter()
            .map(|(amount, currency)| view::cost_text(&amount, currency))
            .collect()
    }
}

#[wasm_bindgen]
impl AbilityGuide {
    /// Solve the goal the page's answers describe (`key=value` lines, one per question shown).
    #[wasm_bindgen(constructor)]
    pub fn new(answers: &str) -> Result<AbilityGuide, String> {
        let chart = chart();
        let pairs = answer_lines(answers);
        let get = |key: &str| answer(&pairs, key);
        let (mut targets, mut grades, mut floors) = (Vec::new(), Vec::new(), Vec::new());
        for (index, slot) in picked(chart, &guide::target_choices(chart), &pairs).into_iter().enumerate() {
            let (Some(option), Some(grade)) = (slot.option, slot.grade) else {
                return Err(view::target_missing(index + 1));
            };
            // A lowest value that was sent must be one the grade shows; none sent asks nothing.
            if slot.floor.is_none() && get(&floor_key(chart, index + 1, option, grade)).is_some() {
                return Err(view::bad_floor(index + 1));
            }
            targets.push(option);
            grades.push(grade);
            floors.push(slot.floor);
        }
        let event = get("event") == Some("true");
        let goal = Goal { floors, targets, grades, event, rates: Vec::new() }.ordered(chart);
        let mut rates = Vec::new();
        for &(currency, default) in rate_currencies(goal.reset_type()) {
            let rate = match get(&format!("rate_{currency}")) {
                Some(text) => text
                    .replace(',', "")
                    .parse::<usize>()
                    .ok()
                    .filter(|rate| *rate <= MAX_RATE)
                    .ok_or_else(|| view::bad_rate(currency, MAX_RATE))? as f64,
                None => default,
            };
            rates.push((currency, rate));
        }
        let session = Session::new(Goal { rates, ..goal }).ok_or(view::UNSOLVABLE)?;
        Ok(AbilityGuide { session })
    }

    pub fn targets(&self) -> Vec<AbilityTarget> {
        let goal = &self.session.goal;
        (0..goal.grades.len())
            .map(|target| AbilityTarget {
                name: self.session.names[target].clone(),
                grade: goal.grades[target].to_string(),
                cells: view::target_cells(chart(), goal.targets[target], goal.grades[target], goal.floors[target])
                    .to_vec(),
            })
            .collect()
    }

    /// The rest of the goal box, as (label, value) rows.
    pub fn info(&self) -> Vec<Pair> {
        let goal = &self.session.goal;
        let mut rows = vec![
            Pair { label: view::RESET_TYPE.into(), value: view::reset_type_text(goal.reset_type()).into(), dim: false },
            Pair { label: view::EVENT.into(), value: view::on_off(goal.event).into(), dim: false },
        ];
        for (index, (currency, value)) in goal.rates.iter().enumerate() {
            let label = if index == 0 { view::RATES } else { "" };
            rows.push(Pair { label: label.into(), value: rate_text(currency, *value), dim: false });
        }
        // The box keeps its rows whatever the goal.
        if goal.rates.is_empty() {
            rows.push(Pair { label: view::RATES.into(), value: view::NO_RATES.into(), dim: true });
        }
        rows
    }

    pub fn lines(&self) -> Vec<usize> {
        self.session.lines()
    }

    /// The question and the answers for the lock on `line`, given the other lines of `state`.
    pub fn lock_field(&self, state: &str, line: usize) -> Result<Field, String> {
        let state = self.state(state)?;
        let open = |t| !state.has_target(t) || state.on_line(line) == Some(t);
        Ok(self.line_field(&format!("lock{line}"), &view::locked_question(line), view::NOT_LOCKED, line, open))
    }

    /// The question and the answers for what showed on the free `line`, given the locks
    /// `state` and what `shown` (locks plus answers so far) already holds.
    pub fn shown_field(&self, state: &str, shown: &str, line: usize) -> Result<Field, String> {
        let (state, shown) = (self.state(state)?, self.state(shown)?);
        let open = |t| !state.has_target(t) && (!shown.has_target(t) || shown.on_line(line) == Some(t));
        Ok(self.line_field(
            &format!("shown{line}"),
            &view::shown_question(line),
            &view::not_shown_choice(&self.session),
            line,
            open,
        ))
    }

    pub fn locks_title(&self) -> String {
        view::LOCKS_TITLE.into()
    }

    pub fn outcome_title(&self) -> String {
        view::OUTCOME_TITLE.into()
    }

    pub fn goal_title(&self) -> String {
        view::GOAL_TITLE.into()
    }

    /// Said after a board was completed.
    pub fn completed(&self) -> String {
        view::COMPLETED.into()
    }

    /// Shown for a line with no target on it.
    pub fn empty_line(&self) -> String {
        view::EMPTY_LINE.into()
    }

    pub fn targets_label(&self) -> String {
        view::TARGETS.into()
    }

    /// What is left to pay from `state`, and what to do when one target shows.
    pub fn board(&self, state: &str) -> Result<AbilityBoard, String> {
        let s = self.state(state)?;
        let session = &self.session;
        if session.problem.terminal(&s) {
            return Ok(AbilityBoard { complete: view::ALREADY_COMPLETE.into(), ..Default::default() });
        }
        let mean = session.mean(&s);
        let plain = |label: &str, value: String| AbilitySummaryRow { label: label.into(), value, emphasis: false };
        let mut summary: Vec<AbilitySummaryRow> = self
            .cost_texts(mean)
            .into_iter()
            .enumerate()
            .map(|(index, value)| AbilitySummaryRow {
                label: if index == 0 { view::COST_LEFT.into() } else { String::new() },
                value,
                emphasis: true,
            })
            .collect();
        summary.push(plain(view::RESETS_LEFT, view::reset_count(mean)));
        summary.push(plain(view::COMPLETION, view::completion(session, &s)));
        let release = view::release_notice(session, &s).zip(worth_releasing(session, &s)).map(|(lines, best)| {
            AbilityRelease { lines: lines.to_vec(), button: view::MENU_RELEASE.into(), state: state_text(&best) }
        });
        let hits = view::single_hits(session, &s)
            .into_iter()
            .map(|row| AbilityHit {
                line: row.line,
                target: row.target,
                grade: row.grade.into(),
                chance: row.chance,
                advice: row.advice,
                kind: match row.kind {
                    Advice::Complete => "complete",
                    Advice::Take => "take",
                    Advice::Skip => "skip",
                }
                .into(),
                cost: row.cost,
                state: state_text(&row.best),
            })
            .collect();
        Ok(AbilityBoard {
            complete: String::new(),
            summary,
            release,
            hits_title: view::HITS_TITLE.into(),
            hit_headers: view::HIT_HEADERS.map(String::from).to_vec(),
            hits,
            note: view::multi_hit_note(session, &s, &format!("'{}'", view::OUTCOME_TITLE)).unwrap_or_default(),
        })
    }

    /// What the player can keep after a reset from `state` left the board at `shown` (the
    /// locks plus whatever showed on the free lines).
    pub fn outcome(&self, state: &str, shown: &str) -> Result<AbilityOutcome, String> {
        let (s, shown_state) = (self.state(state)?, self.state(shown)?);
        let session = &self.session;
        let plain = |kind: &str, message: &str| AbilityOutcome {
            kind: kind.into(),
            message: message.into(),
            ..Default::default()
        };
        if shown_state == s {
            return Ok(plain("none", ""));
        }
        let possible =
            session.problem.shown.get(&s).is_some_and(|row| row.iter().any(|(outcome, _)| *outcome == shown_state));
        if !possible {
            return Err(view::impossible_outcome(shown, state));
        }
        if session.problem.terminal(&shown_state) {
            return Ok(plain("complete", view::COMPLETED));
        }
        let lines = session.lines();
        let choices = session
            .choices(&s, &shown_state)
            .into_iter()
            .map(|choice| {
                let mean = session.mean(&choice.lock);
                AbilityLockChoice {
                    state: state_text(&choice.lock),
                    badge: if choice.best { view::RECOMMENDED.into() } else { String::new() },
                    targets: lines.iter().map(|&line| choice.lock.on_line(line).map_or(-1, |t| t as i32)).collect(),
                    grades: lines
                        .iter()
                        .map(|&line| choice.lock.on_line(line).map_or("", |t| session.grade_on(line, t)).into())
                        .collect(),
                    cost_label: view::CHOICE_COST.into(),
                    cost: self.cost_texts(mean).join(view::COST_JOIN),
                    resets_label: view::CHOICE_RESETS.into(),
                    resets: view::reset_count(mean),
                }
            })
            .collect();
        Ok(AbilityOutcome {
            kind: "choose".into(),
            question: view::LOCK_QUESTION.into(),
            choices,
            ..Default::default()
        })
    }
}
