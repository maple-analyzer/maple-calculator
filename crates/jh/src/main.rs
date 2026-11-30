//! Entry point. No arguments: it opens the TUI.
//!
//! On Windows the exe is usually started by double-click, so its console window closes the
//! moment the process exits. On a crash, wait for Enter so the message can be read.

use std::io::{self, BufRead};

fn wait_for_enter() {
    eprintln!("Enter를 누르면 종료돼요.");
    let _ = io::stdin().lock().lines().next();
}

fn main() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), crossterm::cursor::Show); // select() hides it
        default_hook(info);
        wait_for_enter();
    }));

    if let Err(err) = jh::tui::run() {
        eprintln!("오류: {err}");
        wait_for_enter();
        std::process::exit(1);
    }
}
