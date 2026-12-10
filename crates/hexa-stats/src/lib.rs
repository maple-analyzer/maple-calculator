//! Hexa stat (헥사스탯) calculator: the expected cost of reaching a goal (main option at a
//! level or above, and one sub option at a level or above) under three strategies.
//!
//! `data` -> `game` (the round as a Markov chain over option levels) -> `strategy` (naive,
//! reset when the goal is out of reach, and the expected-cost optimum). `format` and `view`
//! write it as text for the website, `chance` and
//! `chart` the chance of meeting the goal within a number of fragments.

pub mod chance;
pub mod chart;
pub mod data;
pub mod format;
pub mod game;
pub mod report;
pub mod strategy;
pub mod view;
