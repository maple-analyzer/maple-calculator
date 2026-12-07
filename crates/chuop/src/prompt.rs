//! Inline prompts drawn with crossterm: a list question and a typed-decimal question.
//! `select` and the drawing code are `../jh/src/prompt.rs`; `decimal` replaces its `number`.
//!
//! Each prompt redraws its own lines in place (no alternate screen), so answered questions
//! stay in the scrollback above it. Raw mode is held only while a prompt is open.
//!
//! Keys
//!     list:    j/k or arrows move, Enter or l answers, h goes back (when allowed);
//!              Esc and Left also go back, so it works with the Hangul IME on
//!     decimal: digits, '.' and Backspace edit, Enter answers, Esc goes back
//!     both:    Ctrl+C quits (raw mode swallows SIGINT, so it arrives as a key)

use std::io::{self, Write};

use crossterm::cursor::{Hide, MoveToColumn, MoveToPreviousLine, Show};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal::{self, Clear, ClearType};
use crossterm::{execute, queue};

use crate::fixed::Milli;
use crate::theme::{LABEL, MAUVE, NOTE, SUBTEXT0, Style, TEXT, VALUE, paint};

const QMARK: &str = "›";
const POINTER: &str = "»";

pub enum Answer<T> {
    Value(T),
    Back,
}

/// Ctrl+C inside a prompt surfaces as this error kind.
pub fn is_interrupt(err: &io::Error) -> bool {
    err.kind() == io::ErrorKind::Interrupted
}

fn interrupted() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "Ctrl+C")
}

/// Raw mode for the lifetime of the guard; restored on drop, even on panic or early return.
struct RawMode;

impl RawMode {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        Ok(Self)
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        restore_terminal();
    }
}

/// Undo what an open prompt changed: raw mode on, cursor hidden. Also called by the panic
/// hook, which runs before unwinding drops the `RawMode` guard.
pub fn restore_terminal() {
    let _ = execute!(io::stdout(), Show);
    let _ = terminal::disable_raw_mode();
}

/// Next key press. Windows also reports releases, which would make every key act twice.
fn next_key() -> io::Result<KeyEvent> {
    loop {
        if let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
                return Err(interrupted());
            }
            return Ok(key);
        }
    }
}

/// Draws a block of lines in place, replacing whatever it drew last time.
struct Block {
    drawn: usize,
}

impl Block {
    fn new() -> Self {
        Self { drawn: 0 }
    }

    fn clear(&mut self, out: &mut impl Write) -> io::Result<()> {
        if self.drawn > 1 {
            queue!(out, MoveToPreviousLine((self.drawn - 1) as u16))?;
        }
        queue!(out, MoveToColumn(0), Clear(ClearType::FromCursorDown))?;
        self.drawn = 0;
        Ok(())
    }

    fn draw(&mut self, out: &mut impl Write, lines: &[String]) -> io::Result<()> {
        self.clear(out)?;
        // Raw mode does not turn '\n' into a carriage return, hence "\r\n".
        write!(out, "{}", lines.join("\r\n"))?;
        self.drawn = lines.len();
        out.flush()
    }

    /// Replace the block with its answered line, or with nothing when `erase`.
    fn finish(&mut self, out: &mut impl Write, answered: Option<String>) -> io::Result<()> {
        self.clear(out)?;
        if let Some(line) = answered {
            write!(out, "{line}\r\n")?;
        }
        out.flush()
    }

    /// Next key press; on Ctrl+C the block erases itself before the error goes up.
    fn next_key(&mut self, out: &mut impl Write) -> io::Result<KeyEvent> {
        let key = next_key();
        if key.as_ref().is_err_and(is_interrupt) {
            self.finish(out, None)?;
        }
        key
    }
}

fn question_line(message: &str) -> String {
    format!("{} {}", paint(QMARK, Style::bold(MAUVE)), paint(message, Style::bold(TEXT)))
}

/// Same roles as the result header (label, then value), so answers read like its rows.
fn answered_line(message: &str, answer: &str) -> String {
    format!("{} {} {}", paint(QMARK, Style::bold(MAUVE)), paint(message, LABEL), paint(answer, VALUE))
}

/// One list question. Returns the chosen value, or `Back` on h when `back` is allowed.
///
/// `default` preselects that index. `erase` leaves no answered line behind.
/// l also answers (the forward twin of h) but only Enter is advertised.
pub fn select<T: Clone>(
    message: &str,
    options: &[(String, T)],
    default: usize,
    erase: bool,
    back: bool,
) -> io::Result<Answer<T>> {
    let mut out = io::stdout();
    let _raw = RawMode::enter()?;
    queue!(out, Hide)?;
    let hint = if back { "(j/k 이동 · Enter 선택 · h 이전)" } else { "(j/k 이동 · Enter 선택)" };
    let mut pointed = default.min(options.len().saturating_sub(1));
    let mut block = Block::new();
    loop {
        let mut lines = vec![format!("{} {}", question_line(message), paint(hint, NOTE))];
        for (index, (label, _)) in options.iter().enumerate() {
            lines.push(if index == pointed {
                paint(&format!(" {POINTER} {label}"), Style::bold(MAUVE))
            } else {
                paint(&format!("   {label}"), Style::plain(SUBTEXT0))
            });
        }
        block.draw(&mut out, &lines)?;

        match block.next_key(&mut out)?.code {
            KeyCode::Char('j') | KeyCode::Down => pointed = (pointed + 1) % options.len(),
            KeyCode::Char('k') | KeyCode::Up => {
                pointed = (pointed + options.len() - 1) % options.len();
            }
            KeyCode::Enter | KeyCode::Char('l') => {
                let (label, value) = &options[pointed];
                block.finish(&mut out, (!erase).then(|| answered_line(message, label)))?;
                return Ok(Answer::Value(value.clone()));
            }
            KeyCode::Char('h') | KeyCode::Left | KeyCode::Esc if back => {
                block.finish(&mut out, None)?;
                return Ok(Answer::Back);
            }
            _ => {}
        }
    }
}

/// One typed non-negative decimal, prefilled with `default`. Returns it, or `Back` on Esc.
/// Only text that still parses can be typed, so Enter on an empty field simply does nothing.
/// The first key typed replaces the prefill.
pub fn decimal(message: &str, default: Milli, erase: bool) -> io::Result<Answer<Milli>> {
    let mut out = io::stdout();
    let _raw = RawMode::enter()?;
    let mut text = default.to_string();
    let mut prefilled = true;
    let mut block = Block::new();
    loop {
        let hint = paint("(Enter 확인 · Esc 이전)", NOTE);
        block.draw(&mut out, &[format!("{} {hint} {text}", question_line(message))])?;

        match block.next_key(&mut out)?.code {
            KeyCode::Char(ch) if ch.is_ascii_digit() || ch == '.' => {
                let typed = if prefilled { ch.to_string() } else { format!("{text}{ch}") };
                // "." alone becomes "0.", so a fraction can be typed without the zero.
                let typed = if typed == "." { "0.".to_string() } else { typed };
                if Milli::parse(&typed).is_some() {
                    text = typed;
                    prefilled = false;
                }
            }
            KeyCode::Backspace => {
                prefilled = false;
                text.pop();
            }
            KeyCode::Enter => {
                if let Some(value) = Milli::parse(&text) {
                    block.finish(&mut out, (!erase).then(|| answered_line(message, &value.to_string())))?;
                    return Ok(Answer::Value(value));
                }
            }
            KeyCode::Esc => {
                block.finish(&mut out, None)?;
                return Ok(Answer::Back);
            }
            _ => {}
        }
    }
}

/// Remove the line above the cursor (an answered question), leaving the cursor there.
pub fn erase_previous_line() -> io::Result<()> {
    execute!(io::stdout(), MoveToPreviousLine(1), Clear(ClearType::CurrentLine))
}

/// Clear the screen and the scrollback, so earlier results do not linger above.
pub fn clear_screen() -> io::Result<()> {
    execute!(io::stdout(), Clear(ClearType::All), Clear(ClearType::Purge), crossterm::cursor::MoveTo(0, 0))
}
