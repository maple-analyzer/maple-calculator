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

pub fn paint(text: &str, style: Style) -> String {
    let styled = text.with(style.color);
    if style.bold { styled.bold().to_string() } else { styled.to_string() }
}
