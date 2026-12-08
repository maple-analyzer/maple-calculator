//! 추가옵션 for the website: the questions, and the result screen as text from `chuop::view`.
//!
//! The page hands its answers over as `key=value` lines, the keys `chuop::export` reads.

use wasm_bindgen::prelude::wasm_bindgen;

use chuop::config::{COMPONENTS, DEFAULT_ATTACK_TIER, Kind, default_weight, weight_components};
use chuop::fixed::Milli;
use chuop::view::{self, Role};

use crate::field::{Field, Pair, TextCell, TextTable, answer, answer_lines, parsed};

/// What the page calls a tier that need not appear; `chuop::export` has no such value, the
/// key is left out instead.
const ANY_TIER: &str = "any";

/// The key of the target question. A weapon and other equipment are aimed at different
/// targets, so each kind has its own question and the page keeps both answers.
fn target_key(kind: Kind) -> &'static str {
    match kind {
        Kind::Weapon => "target_weapon",
        Kind::Armor => "target_armor",
    }
}

/// Whether some weight among `components`, those that apply to the item, is set. `pairs` are
/// the page's answers.
fn weighted(components: &[&'static str], pairs: &[(&str, &str)]) -> bool {
    // Text that is not a number yet counts as a weight: the target stays while it is typed.
    components.iter().any(|component| match answer(pairs, component) {
        Some(text) => Milli::parse(text).is_none_or(|weight| !weight.is_zero()),
        None => !default_weight(component).is_zero(),
    })
}

/// The decimal questions asked for this item, as (key, what an error calls it), the target
/// last when a weight is set.
fn decimal_questions(kind: Kind, level: u32, pairs: &[(&str, &str)]) -> Vec<(&'static str, String)> {
    let components = weight_components(kind, level);
    let target = weighted(&components, pairs).then(|| (target_key(kind), view::TARGET.to_string()));
    let weights =
        components.into_iter().map(|component| (component, view::weight_label(view::component_unit(component))));
    weights.chain(target).collect()
}

/// What the page's answers say about the item; anything missing or unknown is the first choice.
fn item(pairs: &[(&str, &str)]) -> (Kind, u32, bool) {
    let get = |key: &str| answer(pairs, key);
    let kind = get("kind").and_then(Kind::from_key).unwrap_or(Kind::ALL[0]);
    let levels = chuop::data::levels();
    let top = *levels.last().expect("a level");
    let level = parsed(pairs, "level").filter(|level| levels.contains(level)).unwrap_or(top);
    (kind, level, get("demon_avenger") == Some("1"))
}

/// Every question in order, given the answers so far as `key=value` lines. The form always
/// has the same questions, so it keeps its shape; those that do not apply to the item (the
/// tiers by its kind and job, the weights by what it rolls) are disabled.
#[wasm_bindgen]
pub fn chuop_fields(answers: &str) -> Vec<Field> {
    let pairs = answer_lines(answers);
    let (kind, level, demon_avenger) = item(&pairs);
    let tier = |tier: i64| tier.to_string();
    let attack_tiers = view::attack_tier_choices().into_iter().map(|(label, at_least)| (label, tier(at_least)));
    let hp_tiers = view::hp_tier_choices(level)
        .into_iter()
        .map(|(label, at_least)| (label, at_least.map_or(ANY_TIER.to_string(), tier)));
    let mut fields = vec![
        Field::pick(
            "kind",
            view::KIND,
            Kind::ALL.into_iter().map(|kind| (view::kind_label(kind).to_string(), kind.key().to_string())),
        ),
        Field::pick(
            "level",
            view::LEVEL,
            view::level_choices().into_iter().map(|(label, level)| (label, level.to_string())),
        ),
        Field::pick(
            "demon_avenger",
            view::DEMON_AVENGER,
            view::DEMON_AVENGER_CHOICES.into_iter().map(|(label, on)| (label.to_string(), u8::from(on).to_string())),
        ),
        Field::pick("attack_tier", &view::attack_tier_label(), attack_tiers)
            .starting_at(DEFAULT_ATTACK_TIER.to_string())
            .asked_when(kind == Kind::Weapon),
        Field::pick("hp_tier", view::HP_TIER, hp_tiers).asked_when(demon_avenger),
        Field::heading("weights", &view::weights_heading()),
    ];
    let components = weight_components(kind, level);
    for component in COMPONENTS {
        let field = Field::decimal(component, view::component_unit(component), default_weight(component).to_string());
        fields.push(field.half().asked_when(components.contains(&component)));
    }
    let target = Field::decimal(target_key(kind), view::TARGET, Milli::ZERO.to_string());
    fields.push(target.asked_when(weighted(&components, &pairs)));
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
    /// The footnotes under `sources`.
    pub sources_notes: Vec<String>,
    /// Absent when no weight is set.
    pub nearby: Option<TextTable>,
    /// The footnotes under `nearby`.
    pub nearby_notes: Vec<String>,
    /// The figures, each a titled SVG document.
    pub charts: Vec<ChuopChart>,
}

#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct ChuopChart {
    pub title: String,
    pub svg: String,
}

/// The result for the page's answers (`key=value` lines, one per question asked).
#[wasm_bindgen]
pub fn chuop_report(answers: &str) -> Result<ChuopReport, String> {
    let pairs = answer_lines(answers);
    let (kind, level, _) = item(&pairs);
    // Typed numbers are checked here, so the message names the question, not its key.
    for (key, label) in decimal_questions(kind, level, &pairs) {
        if answer(&pairs, key).is_some_and(|text| Milli::parse(text).is_none()) {
            return Err(view::bad_number(&label));
        }
    }
    // The parser knows one target, and a tier that need not appear by its key being left out.
    let args: Vec<String> = pairs
        .iter()
        .filter(|(_, value)| *value != ANY_TIER)
        .map(|(key, value)| format!("{}={value}", if *key == target_key(kind) { "target" } else { key }))
        .collect();
    let (goal, _path) = chuop::export::parse_args(&args)?;
    let report = chuop::report::build_report(goal);
    Ok(ChuopReport {
        header: view::header(&report)
            .into_iter()
            .map(|row| Pair { label: row.label, value: row.value, dim: row.missing })
            .collect(),
        sources: text_table(view::sources(&report)),
        nearby: view::nearby(&report).map(text_table),
        sources_notes: view::sources_notes(&report),
        nearby_notes: view::nearby_notes(&report),
        charts: chuop::chart::charts(&report)
            .into_iter()
            .map(|chart| ChuopChart { title: chart.title, svg: chart.svg })
            .collect(),
    })
}
