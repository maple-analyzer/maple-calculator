//! A small box-drawn table and a borderless two-column grid. Widths count terminal cells,
//! so Hangul (two cells per syllable) lines up.

use unicode_width::UnicodeWidthStr;

use crate::theme::{LAVENDER, MAUVE, OVERLAY0, Style, paint};

const BORDER: Style = Style::plain(OVERLAY0);
const HEADER: Style = Style::bold(LAVENDER);
const TITLE: Style = Style::bold(MAUVE);

#[derive(Debug, Clone, Copy)]
pub enum Justify {
    Left,
    Right,
    Center,
}

#[derive(Debug, Clone)]
pub struct Cell {
    pub text: String,
    pub style: Option<Style>,
}

impl Cell {
    pub fn new(text: impl Into<String>, style: Style) -> Self {
        Self { text: text.into(), style: Some(style) }
    }

    pub fn bare(text: impl Into<String>) -> Self {
        Self { text: text.into(), style: None }
    }

    fn painted(&self) -> String {
        match self.style {
            Some(style) => paint(&self.text, style),
            None => self.text.clone(),
        }
    }
}

pub fn width(text: &str) -> usize {
    text.width()
}

fn pad(cell: &Cell, target: usize, justify: Justify) -> String {
    let gap = target.saturating_sub(width(&cell.text));
    let (left, right) = match justify {
        Justify::Left => (0, gap),
        Justify::Right => (gap, 0),
        Justify::Center => (gap / 2, gap - gap / 2),
    };
    format!("{}{}{}", " ".repeat(left), cell.painted(), " ".repeat(right))
}

pub struct Table {
    pub title: String,
    pub headers: Option<Vec<String>>,
    pub justify: Vec<Justify>,
    pub rows: Vec<Vec<Cell>>,
}

impl Table {
    /// Lines ready to print. With headers: heavy top and header rule; without: light all round.
    pub fn render(&self) -> Vec<String> {
        let n_cols = self.justify.len();
        let mut widths = vec![0; n_cols];
        for header in self.headers.iter().flatten().enumerate() {
            widths[header.0] = widths[header.0].max(width(header.1));
        }
        for row in &self.rows {
            for (index, cell) in row.iter().enumerate() {
                widths[index] = widths[index].max(width(&cell.text));
            }
        }

        let rule = |left: &str, fill: &str, mid: &str, right: &str| {
            let inner: Vec<String> = widths.iter().map(|w| fill.repeat(w + 2)).collect();
            paint(&format!("{left}{}{right}", inner.join(mid)), BORDER)
        };
        let line = |cells: Vec<String>, bar: &str| {
            let bar = paint(bar, BORDER);
            let inner: Vec<String> = cells.iter().map(|c| format!(" {c} ")).collect();
            format!("{bar}{}{bar}", inner.join(&bar))
        };

        let total_width = widths.iter().map(|w| w + 3).sum::<usize>() + 1;
        let title_gap = total_width.saturating_sub(width(&self.title));
        let mut lines = vec![format!("{}{}", " ".repeat(title_gap / 2), paint(&self.title, TITLE))];

        match &self.headers {
            Some(headers) => {
                lines.push(rule("┏", "━", "┳", "┓"));
                let cells = headers
                    .iter()
                    .zip(&widths)
                    .zip(&self.justify)
                    .map(|((h, w), j)| pad(&Cell::new(h.clone(), HEADER), *w, *j))
                    .collect();
                lines.push(line(cells, "┃"));
                lines.push(rule("┡", "━", "╇", "┩"));
            }
            None => lines.push(rule("┌", "─", "┬", "┐")),
        }
        for row in &self.rows {
            let cells = row.iter().zip(&widths).zip(&self.justify).map(|((cell, w), j)| pad(cell, *w, *j)).collect();
            lines.push(line(cells, "│"));
        }
        lines.push(rule("└", "─", "┴", "┘"));
        lines
    }
}

/// Two left-aligned columns separated by two spaces, no borders.
pub fn grid(rows: &[(Cell, Cell)]) -> Vec<String> {
    let label_width = rows.iter().map(|(l, _)| width(&l.text)).max().unwrap_or(0);
    rows.iter()
        .map(|(label, value)| format!("{}  {}", pad(label, label_width, Justify::Left), value.painted()))
        .collect()
}
