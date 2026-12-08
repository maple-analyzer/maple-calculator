//! The Catppuccin Mocha colours the terminal uses, foreground only, and the one helper that
//! paints text. The palette itself is `theme/mocha.css`.
//!
//! Nothing sets a background or reverse video.

use crossterm::style::{Color, Stylize};

/// A palette colour (`theme/mocha.css`, through `maple-theme`) as the terminal takes it.
const fn rgb(colour: maple_theme::Colour) -> Color {
    let (r, g, b) = colour.rgb();
    Color::Rgb { r, g, b }
}

pub const ROSEWATER: Color = rgb(maple_theme::ROSEWATER);
pub const MAUVE: Color = rgb(maple_theme::MAUVE);
pub const RED: Color = rgb(maple_theme::RED);
pub const PEACH: Color = rgb(maple_theme::PEACH);
pub const YELLOW: Color = rgb(maple_theme::YELLOW);
pub const GREEN: Color = rgb(maple_theme::GREEN);
pub const SKY: Color = rgb(maple_theme::SKY);
pub const LAVENDER: Color = rgb(maple_theme::LAVENDER);
pub const TEXT: Color = rgb(maple_theme::TEXT);
pub const SUBTEXT0: Color = rgb(maple_theme::SUBTEXT0);
pub const OVERLAY1: Color = rgb(maple_theme::OVERLAY1);
pub const OVERLAY0: Color = rgb(maple_theme::OVERLAY0);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub color: Color,
    pub bold: bool,
}

impl Style {
    pub const fn plain(color: Color) -> Self {
        Self { color, bold: false }
    }

    pub const fn bold(color: Color) -> Self {
        Self { color, bold: true }
    }
}

// Roles shared by the prompts and the result screen, so the same thing looks the same in both.
/// Name of an input field or a row ("부위", "목표 옵션").
pub const LABEL: Style = Style::plain(SUBTEXT0);
/// An entered or derived value ("방어구", "Lv.250"), in prompts and in the header alike.
pub const VALUE: Style = Style::bold(ROSEWATER);
/// The one thing to look at: the expected cost or number of uses.
pub const EMPHASIS: Style = Style::bold(PEACH);
/// Hints, legends and footnotes.
pub const NOTE: Style = Style::plain(OVERLAY1);

pub fn paint(text: &str, style: Style) -> String {
    let styled = text.with(style.color);
    if style.bold { styled.bold().to_string() } else { styled.to_string() }
}
