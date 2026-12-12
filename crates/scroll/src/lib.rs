//! 주문서 optimal strategy calculator: 주흔작 (`solver`, scrolls bought with 주문의 흔적, every
//! slot to succeed) and 놀긍작 (`chaos`, 놀라운 긍정의 혼돈 주문서 toward a score).
//!
//! Compute side: `data` -> `config` -> `solver` / `chaos` -> `report` -> `view`. It never touches
//! the terminal: the questions and the result screen are `apps/scroll-tui` (주흔작 only), built
//! on `maple-tui`, and the website through `crates/maple-wasm`.

pub mod chaos;
pub mod config;
pub mod data;
pub mod format;
pub mod report;
pub mod solver;
pub mod view;
