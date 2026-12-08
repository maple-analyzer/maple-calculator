//! The terminal front end every calculator shares: colours, tables, inline prompts and the
//! question form.
//!
//! Drawn by hand with crossterm, no alternate screen. A calculator's own crate computes; its
//! app under `apps/` asks the questions and prints the result with these modules.

pub mod form;
pub mod prompt;
pub mod table;
pub mod theme;
