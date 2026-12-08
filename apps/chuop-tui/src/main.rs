//! Entry point. No arguments: the TUI. `export key=value ...`: write the curve CSV
//! that `verify/` checks.
//!
//! On Windows the exe is usually started by double-click, so its console window closes the
//! moment the process exits. On a crash, wait for Enter so the message can be read.

mod display;
mod save;
mod tui;

use std::io::{self, BufRead};

use chuop::export::parse_args;
use chuop::report::build_report;

use crate::save::write_curve;

fn wait_for_enter() {
    eprintln!("Enter를 누르면 종료돼요.");
    let _ = io::stdin().lock().lines().next();
}

fn export(args: &[String]) -> Result<(), String> {
    let (goal, path) = parse_args(args)?;
    write_curve(&build_report(goal), &path).map_err(|err| format!("{}: {err}", path.display()))?;
    println!("{}", path.display());
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some((command, rest)) = args.split_first() {
        let result = match command.as_str() {
            "export" => export(rest),
            other => Err(format!("{other}: 모르는 명령 (export 만 있음)")),
        };
        if let Err(message) = result {
            eprintln!("오류: {message}");
            std::process::exit(2);
        }
        return;
    }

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
