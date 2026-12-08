//! How numbers are written for the player, as plain text. The TUI and the website both show
//! these strings, so a rounding rule lives here once. No colours, no layout.

use crate::chart::Chart;
use crate::config::{self, CURRENCY_NAMES, UNITS};
use crate::guide::Session;
use crate::strategy::State;

/// Digits with thousands separators.
pub fn grouped(digits: &str) -> String {
    let (int, frac) = digits.split_once('.').map_or((digits, None), |(i, f)| (i, Some(f)));
    let mut out = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if let Some(frac) = frac {
        out.push('.');
        out.push_str(frac);
    }
    out
}

/// One currency amount in whole units, rounded up, e.g. 41,234 fame -> "5만".
pub fn amount(value: f64, currency: &str) -> String {
    let (unit, power, decimals) = UNITS
        .iter()
        .find(|(c, ..)| *c == currency)
        .map(|(_, u, p, d)| (*u, *p, *d))
        .unwrap_or_else(|| panic!("no display unit for {currency:?}"));
    let scaled = round_up(value / 10f64.powi(power), decimals);
    format!("{}{unit}", grouped(&format!("{scaled:.decimals$}")))
}

/// Rounding goes to the player's worse side: costs and reset counts up, chances down.
pub fn round_up(value: f64, decimals: usize) -> f64 {
    round_with(value, decimals, f64::ceil)
}

pub fn round_down(value: f64, decimals: usize) -> f64 {
    round_with(value, decimals, f64::floor)
}

/// `value` rounded at `decimals` by `direction`, except that a value within float noise of a
/// shown step stays on it (5.0000000001 -> 5, not 5.1).
pub fn round_with(value: f64, decimals: usize, direction: fn(f64) -> f64) -> f64 {
    let scale = 10f64.powi(decimals as i32);
    let steps = value * scale;
    let nearest = steps.round();
    (if (steps - nearest).abs() < 1e-6 { nearest } else { direction(steps) }) / scale
}

/// The currency columns of a remaining-spend row, joined as `fame/meso`; the trailing reset count is
/// left out.
pub fn money(session: &Session, values: &[f64]) -> String {
    session.chart().currencies().iter().zip(values).map(|(c, v)| amount(*v, c)).collect::<Vec<_>>().join("/")
}

/// The reset-count column of a remaining-spend row.
pub fn resets(values: &[f64]) -> String {
    format!("{}회", grouped(&format!("{:.0}", round_up(values.last().copied().unwrap_or(0.0), 0))))
}

/// A probability in percent with three significant digits (at least two decimals), so a
/// tiny chance still shows its size: 0.7722%, 0.0000123%.
pub fn percent(p: f64) -> String {
    let pct = p * 100.0;
    if pct <= 0.0 {
        return "0%".into();
    }
    let decimals = (2 - pct.log10().floor() as i32).max(2) as usize;
    format!("{:.decimals$}%", round_down(pct, decimals))
}

/// "명성치 1만 = 500만 메소": an exchange rate as the player types it, both sides in 만.
pub fn rate_text(currency: &str, meso_value: f64) -> String {
    format!(
        "{} 1만 = {}만 {}",
        config::lookup(&CURRENCY_NAMES, currency),
        grouped(&format!("{meso_value}")),
        config::lookup(&CURRENCY_NAMES, Chart::base_currency())
    )
}

/// The lock set to release to when even a reset that shows nothing new should drop a lock,
/// or `None`. Also `None` when the shown (rounded-up) costs come out the same: then keeping
/// the locks costs nothing visible, and a held target makes the character stronger
/// meanwhile (user decision 2026-12-04).
pub fn worth_releasing(session: &Session, s: &State) -> Option<State> {
    let (_, best) = session.no_hit(s)?;
    let visible = money(session, session.mean(&best)) != money(session, session.mean(s));
    (best != *s && visible).then_some(best)
}
