//! Entry point. No arguments: it opens the TUI.
//!
//! On Windows the exe is usually started by double-click, so its console window closes the
//! moment the process exits. On a crash, wait for Enter so the message can be read.

mod display;
mod tui;

use std::io::{self, BufRead};

fn wait_for_enter() {
    eprintln!("Enter를 누르면 종료돼요.");
    let _ = io::stdin().lock().lines().next();
}

fn main() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        maple_tui::prompt::restore_terminal();
        default_hook(info);
        wait_for_enter();
    }));

    if let Err(err) = tui::run() {
        eprintln!("오류: {err}");
        wait_for_enter();
        std::process::exit(1);
    }
}
