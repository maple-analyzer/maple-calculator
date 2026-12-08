"""Catppuccin Mocha, stored once. Every colour in a figure comes from here."""

from __future__ import annotations

import matplotlib as mpl
from cycler import cycler
from matplotlib import font_manager

PALETTE: dict[str, str] = {
    "rosewater": "#f5e0dc",
    "flamingo": "#f2cdcd",
    "pink": "#f5c2e7",
    "mauve": "#cba6f7",
    "red": "#f38ba8",
    "maroon": "#eba0ac",
    "peach": "#fab387",
    "yellow": "#f9e2af",
    "green": "#a6e3a1",
    "teal": "#94e2d5",
    "sky": "#89dceb",
    "sapphire": "#74c7ec",
    "blue": "#89b4fa",
    "lavender": "#b4befe",
    "text": "#cdd6f4",
    "subtext1": "#bac2de",
    "subtext0": "#a6adc8",
    "overlay2": "#9399b2",
    "overlay1": "#7f849c",
    "overlay0": "#6c7086",
    "surface2": "#585b70",
    "surface1": "#45475a",
    "surface0": "#313244",
    "base": "#1e1e2e",
    "mantle": "#181825",
    "crust": "#11111b",
}

# Line colours, in the order series are drawn.
SERIES: tuple[str, ...] = (
    "peach",
    "blue",
    "green",
    "mauve",
    "red",
    "teal",
    "yellow",
    "pink",
)

# Line colour per source key (user decision 2026-12-08), so a source keeps its colour when
# another one is not drawn.
SOURCE_COLOURS: dict[str, str] = {"burning": "red", "black": "blue", "abyss": "green"}


def source_colour(key: str) -> str | None:
    """The colour a source is drawn in; None leaves it to the cycle."""
    name = SOURCE_COLOURS.get(key)
    return PALETTE[name] if name else None


# Fonts tried in order; the first one installed is used (Hangul needs a CJK font).
FONTS: tuple[str, ...] = (
    "Noto Sans CJK KR",
    "NanumGothic",
    "Malgun Gothic",
    "AppleGothic",
    "DejaVu Sans",
)


def installed_font() -> str:
    """The first of `FONTS` this machine has."""
    installed = {font.name for font in font_manager.fontManager.ttflist}
    return next(name for name in FONTS if name in installed)


def apply() -> None:
    """Make Mocha the matplotlib default for this process."""
    color = PALETTE
    mpl.rcParams.update(
        {
            "figure.facecolor": color["base"],
            "savefig.facecolor": color["base"],
            "axes.facecolor": color["base"],
            "axes.edgecolor": color["surface2"],
            "axes.labelcolor": color["subtext1"],
            "axes.titlecolor": color["text"],
            "axes.prop_cycle": cycler(color=[color[name] for name in SERIES]),
            "axes.spines.top": False,
            "axes.spines.right": False,
            "axes.grid": True,
            "grid.color": color["surface0"],
            "text.color": color["text"],
            "xtick.color": color["subtext0"],
            "ytick.color": color["subtext0"],
            "legend.facecolor": color["mantle"],
            "legend.edgecolor": color["surface1"],
            "legend.labelcolor": color["text"],
            "font.family": installed_font(),
            "axes.unicode_minus": False,
        }
    )
