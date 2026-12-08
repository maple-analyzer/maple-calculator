//! Non-interactive use: `key=value` arguments -> a goal -> the curve as CSV
//! (docs/tui.md § Export). The plot and `verify/` both read that file.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::{DEFAULT_ATTACK_TIER, Goal, Kind, MAX_EXPECTED_USES, default_weight, weight_components};
use crate::data;
use crate::fixed::{MAX_WHOLE, Milli};
use crate::report::{Chance, Report, SourceReport};

pub const DEFAULT_PATH: &str = "out/curve.csv";

fn parse_tier(key: &str, text: &str) -> Result<i64, String> {
    let tiers = data::tier_range();
    text.parse().ok().filter(|tier| tiers.contains(tier)).ok_or(format!("{key}={text}: 단계는 {tiers:?} 중 하나"))
}

fn parse_flag(key: &str, text: &str) -> Result<bool, String> {
    match text {
        "1" => Ok(true),
        "0" => Ok(false),
        _ => Err(format!("{key}={text}: 0 또는 1")),
    }
}

/// The goal and the output path named by `key=value` arguments.
pub fn parse_args(args: &[String]) -> Result<(Goal, PathBuf), String> {
    let mut pairs: BTreeMap<&str, &str> = BTreeMap::new();
    for arg in args {
        let (key, value) = arg.split_once('=').ok_or(format!("{arg}: key=value 형식이 아님"))?;
        // The verifier reads the same string into a dict; a repeat would mean two different goals.
        if pairs.insert(key, value).is_some() {
            return Err(format!("{key}: 두 번 적힘"));
        }
    }
    let lookup = |wanted: &str| pairs.get(wanted).copied();

    let kind_text = lookup("kind").ok_or("kind=weapon 또는 kind=armor 가 필요함")?;
    let kind = Kind::from_key(kind_text).ok_or(format!("kind={kind_text}: weapon 또는 armor"))?;
    let level_text = lookup("level").ok_or("level 이 필요함")?;
    let levels = data::levels();
    let level = level_text
        .parse()
        .ok()
        .filter(|level| levels.contains(level))
        .ok_or(format!("level={level_text}: {levels:?} 중 하나"))?;
    let demon_avenger =
        lookup("demon_avenger").map(|text| parse_flag("demon_avenger", text)).transpose()?.unwrap_or(false);

    let attack_tier = lookup("attack_tier").map(|text| parse_tier("attack_tier", text)).transpose()?;
    let attack_tier = match (kind, attack_tier) {
        (Kind::Weapon, tier) => Some(tier.unwrap_or(DEFAULT_ATTACK_TIER)),
        (Kind::Armor, None) => None,
        (Kind::Armor, Some(_)) => return Err("attack_tier 는 무기에만 쓸 수 있음".into()),
    };
    let hp_tier = lookup("hp_tier").map(|text| parse_tier("hp_tier", text)).transpose()?;
    if hp_tier.is_some() && !demon_avenger {
        return Err("hp_tier 는 demon_avenger=1 일 때만 쓸 수 있음".into());
    }

    let decimal = |key: &str, text: &str| {
        Milli::parse(text).ok_or(format!("{key}={text}: 0 이상 {MAX_WHOLE} 이하, 소수 셋째 자리까지의 수"))
    };
    let components = weight_components(kind, level);
    let mut weights = Vec::new();
    for component in &components {
        let weight = match lookup(component) {
            Some(text) => decimal(component, text)?,
            None => default_weight(component),
        };
        weights.push((*component, weight));
    }
    let target = lookup("target").map(|text| decimal("target", text)).transpose()?.unwrap_or(Milli::ZERO);

    let known = ["kind", "level", "demon_avenger", "attack_tier", "hp_tier", "target", "out"];
    if let Some(key) = pairs.keys().find(|key| !known.contains(key) && !components.contains(key)) {
        return Err(format!("{key}: 이 장비에 없는 항목 (환산 가능: {})", components.join(", ")));
    }
    let path = PathBuf::from(lookup("out").unwrap_or(DEFAULT_PATH));
    let goal = Goal::new(kind, level, demon_avenger, attack_tier, hp_tier, weights, target);
    Ok((goal, path))
}

/// The arguments that reproduce `goal`; also the `# key=value` lines of the file.
pub fn goal_args(goal: &Goal) -> Vec<(String, String)> {
    let mut args =
        vec![("kind".to_string(), goal.kind.key().to_string()), ("level".to_string(), goal.level.to_string())];
    if goal.demon_avenger {
        args.push(("demon_avenger".to_string(), "1".to_string()));
    }
    if let Some(tier) = goal.attack_tier {
        args.push(("attack_tier".to_string(), tier.to_string()));
    }
    if let Some(tier) = goal.hp_tier {
        args.push(("hp_tier".to_string(), tier.to_string()));
    }
    // A weight left out means its default, so a default switched off has to be spelled out.
    for (component, weight) in goal.weights.iter().filter(|(component, weight)| *weight != default_weight(component)) {
        args.push((component.to_string(), weight.to_string()));
    }
    args.push(("target".to_string(), goal.target.to_string()));
    args
}

/// One line for the plot title.
fn title(goal: &Goal) -> String {
    goal.summary().into_iter().map(|(_, value)| value).collect::<Vec<_>>().join(" | ")
}

fn curve_csv(report: &Report) -> String {
    let mut text = String::new();
    for (key, value) in goal_args(&report.goal) {
        text.push_str(&format!("# {key}={value}\n"));
    }
    text.push_str(&format!("# title={}\n", title(&report.goal)));
    text.push_str(&format!("# max_expected_uses={MAX_EXPECTED_USES}\n"));
    text.push_str("source_key,source_ko,score,numerator,denominator\n");
    for (index, entry) in report.sources.iter().enumerate() {
        // Sources with equal tier rows share a curve: write it once, named after all of them.
        let same = |other: &&SourceReport| other.source.tiers == entry.source.tiers;
        if report.sources[..index].iter().any(|earlier| same(&earlier)) {
            continue;
        }
        let names: Vec<&str> = report.sources.iter().filter(same).map(|twin| twin.source.name).collect();
        let (key, name, denominator) = (entry.source.key, names.join(" / "), entry.curve.denominator);
        for &(score, numerator) in &entry.curve.points {
            if (Chance { numerator, denominator }).shown() {
                text.push_str(&format!("{key},{name},{score},{numerator},{denominator}\n"));
            }
        }
    }
    text
}

pub fn write_curve(report: &Report, path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, curve_csv(report))
}
