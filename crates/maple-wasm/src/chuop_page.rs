//! 추가옵션 for the website: the questions, and the result screen as text from `chuop::view`.
//!
//! The page hands its answers over as `key=value` lines, the keys `chuop::export` reads.

use wasm_bindgen::prelude::wasm_bindgen;

use chuop::config::{COMPONENTS, DEFAULT_ATTACK_TIER, Kind, default_weight, weight_components};
use chuop::fixed::{MAX_WHOLE, Milli};
use chuop::view::{self, Role};

use crate::field::{Field, Pair, TextCell, TextTable, answer_lines};

fn tiers_down() -> Vec<(String, String)> {
    chuop::data::tier_range().into_iter().rev().map(|tier| (view::tier_choice(tier), tier.to_string())).collect()
}

/// The decimal questions that apply to this item, as (key, label), the target last when a
/// weight is set. `answered` gives the text typed for a key, if any.
fn decimal_questions<'a>(
    kind: Kind,
    level: u32,
    answered: impl Fn(&str) -> Option<&'a str>,
) -> Vec<(&'static str, String)> {
    let components = weight_components(kind, level);
    let mut questions = Vec::new();
    let mut weighted = false;
    for (component, unit) in COMPONENTS.into_iter().filter(|(component, _)| components.contains(component)) {
        // Text that is not a number yet counts as a weight: the target stays while it is typed.
        weighted |= match answered(component) {
            Some(text) => Milli::parse(text).is_none_or(|weight| !weight.is_zero()),
            None => !default_weight(component).is_zero(),
        };
        questions.push((component, view::weight_label(unit)));
    }
    if weighted {
        questions.push(("target", view::TARGET.to_string()));
    }
    questions
}

/// What the page's answers say about the item; anything missing or unknown is the first choice.
fn item<'a>(pairs: &[(&'a str, &'a str)]) -> (Kind, u32, bool) {
    let get = |wanted: &str| pairs.iter().find(|(key, _)| *key == wanted).map(|(_, value)| *value);
    let kind = get("kind").and_then(Kind::from_key).unwrap_or(Kind::ALL[0]);
    let levels = chuop::data::levels();
    let top = *levels.last().expect("a level");
    let level = get("level").and_then(|text| text.parse().ok()).filter(|level| levels.contains(level)).unwrap_or(top);
    (kind, level, get("demon_avenger") == Some("1"))
}

/// The questions in order, given the answers so far as `key=value` lines. Which questions
/// there are depends on the item: the tiers on its kind and job, the weights on what it rolls.
#[wasm_bindgen]
pub fn chuop_fields(answers: &str) -> Vec<Field> {
    let pairs = answer_lines(answers);
    let (kind, level, demon_avenger) = item(&pairs);
    let mut fields = vec![
        Field::pick(
            "kind",
            view::KIND,
            Kind::ALL.into_iter().map(|kind| (kind.label().to_string(), kind.key().to_string())),
        ),
        // Highest first, as in the TUI.
        Field::pick(
            "level",
            view::LEVEL,
            chuop::data::levels().into_iter().rev().map(|level| (level.to_string(), level.to_string())),
        ),
        Field::pick(
            "demon_avenger",
            view::DEMON_AVENGER,
            view::DEMON_AVENGER_CHOICES.into_iter().map(|(label, on)| (label.to_string(), u8::from(on).to_string())),
        ),
    ];
    if kind == Kind::Weapon {
        fields.push(
            Field::pick("attack_tier", &view::attack_tier_label(), tiers_down())
                .starting_at(DEFAULT_ATTACK_TIER.to_string()),
        );
    }
    if demon_avenger {
        let mut choices = tiers_down();
        choices.push((view::ANY_TIER.to_string(), "any".to_string()));
        fields.push(Field::pick("hp_tier", &view::hp_tier_label(), choices));
    }
    let answered = |wanted: &str| pairs.iter().find(|(key, _)| *key == wanted).map(|(_, value)| *value);
    for (key, label) in decimal_questions(kind, level, answered) {
        fields.push(Field::decimal(key, &label, default_weight(key).to_string()));
    }
    fields
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Label => "label",
        Role::Number => "number",
        Role::Emphasis => "emphasis",
        Role::Note => "note",
    }
}

fn text_table(table: view::Table) -> TextTable {
    let cells = table
        .rows
        .into_iter()
        .flatten()
        .map(|cell| TextCell { text: cell.text, role: role_name(cell.role).to_string() })
        .collect();
    TextTable { title: table.title, headers: table.headers, cells }
}

/// The result screen, top to bottom.
#[wasm_bindgen(getter_with_clone)]
pub struct ChuopReport {
    pub header: Vec<Pair>,
    pub sources: TextTable,
    /// Absent when no weight is set.
    pub nearby: Option<TextTable>,
    pub nearby_note: String,
}

/// The result for the page's answers (`key=value` lines, one per question shown).
#[wasm_bindgen]
pub fn chuop_report(answers: &str) -> Result<ChuopReport, String> {
    let pairs = answer_lines(answers);
    let (kind, level, _) = item(&pairs);
    let answered = |wanted: &str| pairs.iter().find(|(key, _)| *key == wanted).map(|(_, value)| *value);
    // Typed numbers are checked here, so the message names the question, not its key.
    for (key, label) in decimal_questions(kind, level, answered) {
        if answered(key).is_some_and(|text| Milli::parse(text).is_none()) {
            return Err(format!("{label}: 0 이상 {MAX_WHOLE} 이하, 소수 셋째 자리까지의 수를 넣어 주세요."));
        }
    }
    // "any" is the page's word for a tier that need not appear: the key is left out.
    let args: Vec<String> =
        pairs.iter().filter(|(_, value)| *value != "any").map(|(key, value)| format!("{key}={value}")).collect();
    let (goal, _path) = chuop::export::parse_args(&args)?;
    let report = chuop::report::build_report(goal);
    Ok(ChuopReport {
        header: view::header(&report).into_iter().map(|(label, value)| Pair { label, value }).collect(),
        sources: text_table(view::sources(&report)),
        nearby: view::nearby(&report).map(text_table),
        nearby_note: view::nearby_note(),
    })
}
