//! Catppuccin Mocha palette, foreground colours only, and the one helper that paints text.
//!
//! Nothing sets a background or reverse video.

use crossterm::style::{Color, Stylize};

const fn rgb(hex: u32) -> Color {
    Color::Rgb { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8 }
}

pub const ROSEWATER: Color = rgb(0xf5e0dc);
pub const MAUVE: Color = rgb(0xcba6f7);
pub const RED: Color = rgb(0xf38ba8);
pub const PEACH: Color = rgb(0xfab387);
pub const YELLOW: Color = rgb(0xf9e2af);
pub const GREEN: Color = rgb(0xa6e3a1);
pub const SKY: Color = rgb(0x89dceb);
pub const LAVENDER: Color = rgb(0xb4befe);
pub const TEXT: Color = rgb(0xcdd6f4);
pub const SUBTEXT0: Color = rgb(0xa6adc8);
pub const OVERLAY1: Color = rgb(0x7f849c);
pub const OVERLAY0: Color = rgb(0x6c7086);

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
