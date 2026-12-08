//! Reference values (docs/verify.md) and properties the model must keep.

use chuop::export::{goal_args, parse_args};
use chuop::fixed::Milli;
use chuop::model::binomial;
use chuop::report::{Report, build_report};

fn report(args: &str) -> Report {
    let args: Vec<String> = args.split_whitespace().map(String::from).collect();
    build_report(parse_args(&args).expect("valid arguments").0)
}

/// Expected uses of `source` for the report's own target.
fn uses(report: &Report, source: &str) -> Option<u64> {
    let entry = report.sources.iter().find(|entry| entry.source.key == source).expect("source");
    entry.chance(report.goal.target).expected_uses()
}

#[test]
fn weapon_attack_tier_7_takes_475_black_flames() {
    // 4/19 that attack appears, 1% that it is tier 7.
    let report = report("kind=weapon level=200 attack_tier=7");
    assert_eq!(uses(&report, "black"), Some(475));
    assert_eq!(uses(&report, "reset"), Some(475));
    assert_eq!(uses(&report, "burning"), None); // it cannot roll tier 7
}

#[test]
fn level_160_armor_score_120_takes_about_119_black_flames() {
    let report = report("kind=armor level=160 str=1 attack=3 all_stat=10 target=120");
    assert_eq!(uses(&report, "black"), Some(119));
    // 1% all-stat = 10 is assumed when not given.
    let defaulted = self::report("kind=armor level=160 str=1 attack=3 target=120");
    assert_eq!(defaulted.sources[0].curve, report.sources[0].curve);
    let without = self::report("kind=armor level=160 str=1 attack=3 all_stat=0 target=120");
    assert!(uses(&without, "black") > Some(119), "all_stat=0 must switch the default off");
}

#[test]
fn a_target_of_zero_without_required_options_always_succeeds() {
    let report = report("kind=armor level=160 str=1 dex=0.03 target=0");
    for entry in &report.sources {
        let chance = entry.chance(Milli::ZERO);
        assert_eq!(chance.numerator, chance.denominator, "{}", entry.source.key);
    }
}

#[test]
fn zero_weight_options_do_not_change_the_answer() {
    // DEX at weight 0 is junk; giving it explicitly must not matter.
    let plain = report("kind=armor level=250 str=1 all_stat=10 target=150");
    let explicit = report("kind=armor level=250 str=1 dex=0 int=0 all_stat=10 target=150");
    for (a, b) in plain.sources.iter().zip(&explicit.sources) {
        assert_eq!(a.curve, b.curve);
    }
}

#[test]
fn the_curve_only_falls_and_starts_at_the_required_mass() {
    let report =
        report("kind=weapon level=250 demon_avenger=1 attack_tier=6 hp_tier=5 str=1 boss_damage=14 target=100");
    let black = report.sources.iter().find(|entry| entry.source.key == "black").expect("black");
    let numerators: Vec<u64> = black.curve.points.iter().map(|(_, numerator)| *numerator).collect();
    assert!(numerators.windows(2).all(|pair| pair[0] > pair[1]));
    // Attack >= 6 (26%) and HP >= 5 (71%) both present: C(17,2) of the C(19,4) sets.
    let expected = binomial(17, 2) * 26 * 71 * 100 * 100;
    assert_eq!(numerators[0], expected);
}

#[test]
fn rejects_arguments_that_do_not_fit_the_item() {
    for args in [
        "kind=armor level=160 attack_tier=6",
        "kind=armor level=160 hp_tier=5",
        "kind=armor level=160 boss_damage=14",
        "kind=weapon level=160 attack=3",
        "kind=armor level=155",
        "kind=armor level=160 str=0.0001",
        "kind=armor level=160 str=1 str=2",
        "kind=armor level=160 str=9000000000000000",
    ] {
        let args: Vec<String> = args.split_whitespace().map(String::from).collect();
        assert!(parse_args(&args).is_err(), "{args:?}");
    }
}

#[test]
fn the_entered_target_keeps_its_row_even_at_zero() {
    // All-stat defaults to 10, so the table is drawn; the default target of 0 must be in it.
    let report = report("kind=weapon level=200 attack_tier=7");
    assert_eq!(report.nearby.first(), Some(&Milli::ZERO));
}

#[test]
fn the_exported_arguments_reproduce_the_goal() {
    for args in [
        "kind=armor level=160 str=1 all_stat=0 target=120",
        "kind=armor level=160 str=1 attack=3 target=120",
        "kind=weapon level=250 demon_avenger=1 attack_tier=5 hp_tier=3 boss_damage=10 all_stat=9.5 target=60",
    ] {
        let goal = report(args).goal;
        let again: Vec<String> = goal_args(&goal).into_iter().map(|(key, value)| format!("{key}={value}")).collect();
        assert_eq!(parse_args(&again).expect("exported arguments").0, goal, "{args}");
    }
}

#[test]
fn a_target_without_any_weight_is_dropped() {
    let report = report("kind=armor level=160 all_stat=0 target=120");
    assert_eq!(report.goal.target, Milli::ZERO);
    assert!(report.nearby.is_empty());
}

#[test]
fn sources_with_the_same_tier_row_share_one_curve() {
    let report = report("kind=armor level=160 str=1 attack=3 target=120");
    let curve = |key: &str| &report.sources.iter().find(|entry| entry.source.key == key).expect("source").curve;
    assert_eq!(curve("black"), curve("reset"));
    assert_ne!(curve("black"), curve("abyss"));
}
