//! Inline prompts drawn with crossterm: a list question, a typed number or decimal, a
//! pick-several list, and a list of boxed multi-line choices.
//!
//! Each prompt redraws its own lines in place (no alternate screen). Raw mode is held only
//! while a prompt is open. Long lists scroll so the prompt never outgrows the terminal,
//! which in-place redrawing cannot survive.
//!
//! Keys
//!     lists:   j/k or arrows move, Enter or l answers, h goes back (when allowed);
//!              Esc and Left also go back, so it works with the Hangul IME on
//!     several: Space toggles the pointed item
//!     number:  digits and Backspace edit, Enter answers, Esc goes back
//!     decimal: digits, '.' and Backspace edit, Enter answers, Esc goes back
//!     all:     Ctrl+C quits (raw mode swallows SIGINT, so it arrives as a key)

use std::fmt::Display;
use std::io::{self, Write};

use crossterm::cursor::{Hide, MoveToColumn, MoveToPreviousLine, Show};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal::{self, Clear, ClearType};
use crossterm::{execute, queue};

use crate::table::width;
use crate::theme::{LABEL, MAUVE, NOTE, ROSEWATER, SUBTEXT0, Style, TEXT, VALUE, paint};

const QMARK: &str = "›";
const POINTER: &str = "»";
/// Rows kept free below a scrolled list (the question line, the scroll marks, the cursor).
const CHROME_ROWS: usize = 4;

pub enum Answer<T> {
    Value(T),
    Back,
}

impl<T> Answer<T> {
    /// The answer with its value passed through `f`; `Back` stays `Back`.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Answer<U> {
        match self {
            Answer::Value(value) => Answer::Value(f(value)),
            Answer::Back => Answer::Back,
        }
    }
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

/// Terminal rows `line` takes once a line wider than the terminal wraps; 1 whenever it fits,
/// so on a wide enough terminal every count below equals the number of lines.
fn rows_of(line: &str, cols: usize) -> usize {
    let mut plain = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            // skip a CSI colour sequence: ESC [ parameters final-letter
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            plain.push(c);
        }
    }
    width(&plain).div_ceil(cols.max(1)).max(1)
}

fn columns() -> usize {
    terminal::size().map(|(cols, _)| cols as usize).unwrap_or(80)
}

/// Draws a block of lines in place, replacing whatever it drew last time.
struct Block {
    drawn: usize, // terminal rows, counting wrapped lines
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
        let cols = columns();
        self.drawn = lines.iter().map(|line| rows_of(line, cols)).sum();
        out.flush()
    }

    /// Replace the block with its answered line, or with nothing when there is none.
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

/// Same roles as a result header (label, then value), so answers read like its rows.
fn answered_line(message: &str, answer: &str) -> String {
    format!("{} {} {}", paint(QMARK, Style::bold(MAUVE)), paint(message, LABEL), paint(answer, VALUE))
}

/// Terminal rows a prompt may use for its items.
fn room() -> usize {
    let rows = terminal::size().map(|(_, rows)| rows as usize).unwrap_or(24);
    rows.saturating_sub(CHROME_ROWS).max(3)
}

/// The first visible item so that `pointed` stays in a window of `visible` items.
fn scroll(offset: usize, pointed: usize, visible: usize) -> usize {
    if pointed < offset {
        pointed
    } else if pointed >= offset + visible {
        pointed + 1 - visible
    } else {
        offset
    }
}

/// "↑ 3개 더" / "↓ 5개 더" marks around a scrolled window, or nothing when all fits.
fn scroll_marks(offset: usize, visible: usize, total: usize) -> (Option<String>, Option<String>) {
    if visible >= total {
        return (None, None);
    }
    let above = (offset > 0).then(|| paint(&format!("   ↑ {offset}개 더"), NOTE));
    let below_count = total - offset - visible;
    let below = (below_count > 0).then(|| paint(&format!("   ↓ {below_count}개 더"), NOTE));
    (above, below)
}

/// The pointer after j/k (or the arrows), wrapping around `len` items; `None` for other keys.
fn moved(code: KeyCode, pointed: usize, len: usize) -> Option<usize> {
    match code {
        KeyCode::Char('j') | KeyCode::Down => Some((pointed + 1) % len),
        KeyCode::Char('k') | KeyCode::Up => Some((pointed + len - 1) % len),
        _ => None,
    }
}

fn back_hint(back: bool) -> &'static str {
    if back { " · h 이전" } else { "" }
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
    let hint = format!("(j/k 이동 · Enter 선택{})", back_hint(back));
    let mut pointed = default.min(options.len().saturating_sub(1));
    let mut offset = 0;
    let mut block = Block::new();
    loop {
        let visible = options.len().min(room());
        offset = scroll(offset, pointed, visible);
        let (above, below) = scroll_marks(offset, visible, options.len());
        let mut lines = vec![format!("{} {}", question_line(message), paint(&hint, NOTE))];
        lines.extend(above);
        for (index, (label, _)) in options.iter().enumerate().skip(offset).take(visible) {
            lines.push(if index == pointed {
                paint(&format!(" {POINTER} {label}"), Style::bold(MAUVE))
            } else {
                paint(&format!("   {label}"), Style::plain(SUBTEXT0))
            });
        }
        lines.extend(below);
        block.draw(&mut out, &lines)?;

        let code = block.next_key(&mut out)?.code;
        if let Some(next) = moved(code, pointed, options.len()) {
            pointed = next;
            continue;
        }
        match code {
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

/// Pick exactly `count` items. Space toggles; Enter answers once `count` are picked.
/// `picked` preselects indices. Returns the values in the order they were picked.
pub fn multi_select<T: Clone>(
    message: &str,
    options: &[(String, T)],
    count: usize,
    picked: &[usize],
    back: bool,
) -> io::Result<Answer<Vec<T>>> {
    let mut out = io::stdout();
    let _raw = RawMode::enter()?;
    queue!(out, Hide)?;
    let hint = format!("(j/k 이동 · Space 선택 · Enter 확인{})", back_hint(back));
    let mut picked: Vec<usize> = picked.iter().copied().filter(|&i| i < options.len()).take(count).collect();
    let mut pointed = 0;
    let mut offset = 0;
    let mut block = Block::new();
    loop {
        let visible = options.len().min(room().saturating_sub(1).max(3));
        offset = scroll(offset, pointed, visible);
        let (above, below) = scroll_marks(offset, visible, options.len());
        let tally = paint(&format!("{}/{count}", picked.len()), VALUE);
        let mut lines = vec![format!("{} {} {}", question_line(message), tally, paint(&hint, NOTE))];
        lines.extend(above);
        for (index, (label, _)) in options.iter().enumerate().skip(offset).take(visible) {
            let on = picked.contains(&index);
            let mark = if on { "[✓]" } else { "[ ]" };
            lines.push(if index == pointed {
                paint(&format!(" {POINTER} {mark} {label}"), Style::bold(MAUVE))
            } else if on {
                paint(&format!("   {mark} {label}"), Style::bold(ROSEWATER))
            } else {
                paint(&format!("   {mark} {label}"), Style::plain(SUBTEXT0))
            });
        }
        lines.extend(below);
        if picked.len() != count {
            lines.push(paint(&format!("   {count}개를 골라야 Enter로 넘어가요."), NOTE));
        }
        block.draw(&mut out, &lines)?;

        let code = block.next_key(&mut out)?.code;
        if let Some(next) = moved(code, pointed, options.len()) {
            pointed = next;
            continue;
        }
        match code {
            KeyCode::Char(' ') => {
                if let Some(at) = picked.iter().position(|&i| i == pointed) {
                    picked.remove(at);
                } else if picked.len() < count {
                    picked.push(pointed);
                }
            }
            KeyCode::Enter | KeyCode::Char('l') if picked.len() == count => {
                block.finish(&mut out, None)?;
                return Ok(Answer::Value(picked.iter().map(|&i| options[i].1.clone()).collect()));
            }
            KeyCode::Char('h') | KeyCode::Left | KeyCode::Esc if back => {
                block.finish(&mut out, None)?;
                return Ok(Answer::Back);
            }
            _ => {}
        }
    }
}

/// A list question whose choices are blocks of several plain lines (e.g. a boxed board).
/// The pointed block is drawn in the cursor colour, its middle line marked. h always goes
/// back.
pub fn select_blocks<T: Clone>(message: &str, blocks: &[(Vec<String>, T)], default: usize) -> io::Result<Answer<T>> {
    let mut out = io::stdout();
    let _raw = RawMode::enter()?;
    queue!(out, Hide)?;
    let hint = "(j/k 이동 · Enter 선택 · h 이전)";
    let mut pointed = default.min(blocks.len().saturating_sub(1));
    let mut offset = 0;
    let mut block = Block::new();
    loop {
        let cols = columns();
        let height = blocks
            .iter()
            .map(|(lines, _)| lines.iter().map(|row| rows_of(&format!("   {row}"), cols)).sum::<usize>())
            .max()
            .unwrap_or(1);
        let visible = (room().saturating_sub(2) / height).clamp(1, blocks.len());
        offset = scroll(offset, pointed, visible);
        let (above, below) = scroll_marks(offset, visible, blocks.len());
        let mut lines = vec![format!("{} {}", question_line(message), paint(hint, NOTE))];
        lines.extend(above);
        for (index, (rows, _)) in blocks.iter().enumerate().skip(offset).take(visible) {
            let middle = rows.len() / 2;
            for (r, row) in rows.iter().enumerate() {
                lines.push(if index == pointed {
                    let mark = if r == middle { POINTER } else { " " };
                    paint(&format!(" {mark} {row}"), Style::bold(MAUVE))
                } else {
                    paint(&format!("   {row}"), Style::plain(SUBTEXT0))
                });
            }
        }
        lines.extend(below);
        block.draw(&mut out, &lines)?;

        let code = block.next_key(&mut out)?.code;
        if let Some(next) = moved(code, pointed, blocks.len()) {
            pointed = next;
            continue;
        }
        match code {
            KeyCode::Enter | KeyCode::Char('l') => {
                block.finish(&mut out, None)?;
                return Ok(Answer::Value(blocks[pointed].1.clone()));
            }
            KeyCode::Char('h') | KeyCode::Left | KeyCode::Esc => {
                block.finish(&mut out, None)?;
                return Ok(Answer::Back);
            }
            _ => {}
        }
    }
}

/// One typed integer in 0..=`max`, prefilled with `default`. Returns it, or `Back` on Esc.
/// Unless `erase`, the answered line shows the number followed by `unit` (e.g. "장").
/// Only digits can be typed, so Enter on an empty field simply does nothing. The first digit
/// typed replaces the prefill, and the text is kept without leading zeros (0 then 5 gives 5).
pub fn number(message: &str, default: usize, max: usize, unit: &str, erase: bool) -> io::Result<Answer<usize>> {
    let mut out = io::stdout();
    let _raw = RawMode::enter()?;
    let mut text = default.to_string();
    let mut prefilled = true;
    let mut block = Block::new();
    loop {
        let hint = paint("(Enter 확인 · Esc 이전)", NOTE);
        block.draw(&mut out, &[format!("{} {hint} {text}", question_line(message))])?;

        match block.next_key(&mut out)?.code {
            KeyCode::Char(ch) if ch.is_ascii_digit() => {
                if prefilled {
                    text.clear();
                    prefilled = false;
                }
                match format!("{text}{ch}").parse::<usize>() {
                    Ok(value) if value <= max => text = value.to_string(),
                    _ => {}
                }
            }
            KeyCode::Backspace => {
                prefilled = false;
                text.pop();
            }
            KeyCode::Enter => {
                if let Ok(value) = text.parse() {
                    block.finish(&mut out, (!erase).then(|| answered_line(message, &format!("{text}{unit}"))))?;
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

/// One typed non-negative decimal, prefilled with `default`. Returns it, or `Back` on Esc.
/// `parse` decides what a decimal is (how many places, how large): only text it accepts can
/// be typed, so Enter on an empty field simply does nothing. The first key typed replaces
/// the prefill.
pub fn decimal<T: Display>(
    message: &str,
    default: &T,
    parse: impl Fn(&str) -> Option<T>,
    erase: bool,
) -> io::Result<Answer<T>> {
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
                if parse(&typed).is_some() {
                    text = typed;
                    prefilled = false;
                }
            }
            KeyCode::Backspace => {
                prefilled = false;
                text.pop();
            }
            KeyCode::Enter => {
                if let Some(value) = parse(&text) {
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

/// Clear the screen and the scrollback, so earlier screens do not linger above.
pub fn clear_screen() -> io::Result<()> {
    execute!(io::stdout(), Clear(ClearType::All), Clear(ClearType::Purge), crossterm::cursor::MoveTo(0, 0))
}
