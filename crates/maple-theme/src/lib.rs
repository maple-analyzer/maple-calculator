//! The Catppuccin Mocha palette, read at compile time from `theme/mocha.css`: the one place
//! the colours are written. The website imports that file and `scripts/record-demo.py` reads
//! it, so the terminal, the figures, the page and the demos cannot drift apart.
//!
//! A name the file does not hold, or a line not written `--name: #rrggbb;`, fails the build.

const CSS: &str = include_str!("../../../theme/mocha.css");

/// One colour of the palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colour {
    /// As CSS and SVG write it: `#rrggbb`.
    pub hex: &'static str,
}

const fn digit(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => byte - b'0',
        b'a'..=b'f' => byte - b'a' + 10,
        _ => panic!("theme/mocha.css: a colour is written #rrggbb, in lower case"),
    }
}

/// The two hex digits of `hex` at `at`, as a number.
const fn channel(hex: &[u8], at: usize) -> u8 {
    digit(hex[at]) * 16 + digit(hex[at + 1])
}

impl Colour {
    /// Red, green and blue, each 0 to 255.
    pub const fn rgb(self) -> (u8, u8, u8) {
        let hex = self.hex.as_bytes();
        (channel(hex, 1), channel(hex, 3), channel(hex, 5))
    }
}

const fn starts_with(text: &[u8], at: usize, prefix: &[u8]) -> bool {
    if at + prefix.len() > text.len() {
        return false;
    }
    let mut index = 0;
    while index < prefix.len() {
        if text[at + index] != prefix[index] {
            return false;
        }
        index += 1;
    }
    true
}

/// The colour the file gives `name`, from its line `--name: #rrggbb;`.
const fn colour(name: &str) -> Colour {
    const HEX_LENGTH: usize = "#rrggbb".len();
    let (css, name) = (CSS.as_bytes(), name.as_bytes());
    let mut at = 0;
    while at < css.len() {
        let value = at + 2 + name.len() + 2;
        if starts_with(css, at, b"--") && starts_with(css, at + 2, name) && starts_with(css, value - 2, b": #") {
            let (_, rest) = css.split_at(value);
            let (hex, _) = rest.split_at(HEX_LENGTH);
            let colour = match core::str::from_utf8(hex) {
                Ok(hex) => Colour { hex },
                Err(_) => panic!("theme/mocha.css: a colour is written #rrggbb"),
            };
            colour.rgb(); // checks the digits
            return colour;
        }
        at += 1;
    }
    panic!("theme/mocha.css has no such colour")
}

macro_rules! palette {
    ($($constant:ident $name:literal)*) => {
        $(pub const $constant: Colour = colour($name);)*
    };
}

palette! {
    ROSEWATER "rosewater"
    FLAMINGO "flamingo"
    PINK "pink"
    MAUVE "mauve"
    RED "red"
    MAROON "maroon"
    PEACH "peach"
    YELLOW "yellow"
    GREEN "green"
    TEAL "teal"
    SKY "sky"
    SAPPHIRE "sapphire"
    BLUE "blue"
    LAVENDER "lavender"
    TEXT "text"
    SUBTEXT1 "subtext1"
    SUBTEXT0 "subtext0"
    OVERLAY2 "overlay2"
    OVERLAY1 "overlay1"
    OVERLAY0 "overlay0"
    SURFACE2 "surface2"
    SURFACE1 "surface1"
    SURFACE0 "surface0"
    BASE "base"
    MANTLE "mantle"
    CRUST "crust"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_read_from_the_css_file() {
        assert_eq!(BLUE.hex, "#89b4fa");
        assert_eq!(BLUE.rgb(), (0x89, 0xb4, 0xfa));
        // `--subtext1` must not be taken for `--subtext0`, nor `--surface0` for `--surface1`.
        assert_eq!((SUBTEXT1.hex, SUBTEXT0.hex), ("#bac2de", "#a6adc8"));
        assert_eq!(CRUST.hex, "#11111b");
    }
}
