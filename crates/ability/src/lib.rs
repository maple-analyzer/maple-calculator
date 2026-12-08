//! Ability lock guide: the optimal locking strategy for three target options.
//!
//! Compute side: `data` -> `config` -> `chart` -> `strategy` -> `guide`. It never touches the terminal:
//! the questions and the result screen are `apps/ability-tui`, built on `maple-tui`.

pub mod chart;
pub mod config;
pub mod data;
pub mod format;
pub mod guide;
pub mod strategy;
pub mod view;
