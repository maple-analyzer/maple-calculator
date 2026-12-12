"""Record one calculator's TUI as docs/demo/<app>.gif: run the release binary in a pty, type
a fixed key script, write the output as an asciicast v2 file and let `agg` draw the GIF.

Standard library only; `just demo-gif <app>` runs it with the system python3.

    usage: record-demo.py APP [--screens]

`--screens` prints the screen (ANSI stripped) after every step instead, to tune a script.
Needs `agg` and assets/fonts/D2Coding*.ttf, both local only.
"""

import codecs
import fcntl
import json
import os
import pty
import re
import select
import struct
import subprocess
import sys
import termios
import time
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KEY_GAP = 0.12  # seconds between the keys of one step
# agg's theme: background, foreground, then the 16 terminal colours, by their names in
# theme/mocha.css.
THEME_COLOURS = [
    "base",
    "text",
    "surface1",
    "red",
    "green",
    "yellow",
    "blue",
    "pink",
    "teal",
    "subtext1",
    "surface2",
    "red",
    "green",
    "yellow",
    "blue",
    "pink",
    "teal",
    "subtext0",
]


def theme() -> str:
    """The `--theme` argument for agg, read from the palette file."""
    palette = dict(re.findall(r"--(\w+): #([0-9a-f]{6});", (ROOT / "theme" / "mocha.css").read_text(encoding="utf-8")))
    return ",".join(palette[name] for name in THEME_COLOURS)


# Rendered at 2x (32px) and meant to be shown at half width, so it reads as 16px but stays
# sharp on HiDPI screens.
FONT_SIZE = 32


@dataclass(frozen=True)
class Demo:
    binary: str  # under target/release
    cols: int
    rows: int
    first_wait: float  # seconds on the first screen
    script: list[tuple[str, float]]  # (keys, seconds to hold the screen afterwards); \r is Enter
    last_frame: int  # seconds the GIF holds its last frame


DEMOS = {
    # Every question answered with its first option. The result screen for 방어구 is 46 rows,
    # 72 cells wide.
    "scroll": Demo("scroll-optimizer", 74, 47, 1.2, [("\r", 0.7)] * 12, 12),
    # The advice table is 115 cells wide, the first one 36 rows.
    "ability": Demo(
        "ability-guide",
        116,
        37,
        1.5,
        [
            (" ", 0.5),  # 보공
            ("j", 0.25),
            (" ", 0.5),  # 상추뎀
            ("jjjj", 0.6),
            (" ", 1.0),  # 크리
            ("\r", 1.2),
            ("j", 0.4),
            ("\r", 0.8),  # 보공 유니크
            ("j", 0.4),
            ("\r", 0.8),  # 상추뎀 유니크
            ("\r", 1.0),  # 크리 레전드리
            ("\r", 1.0),  # 반값 이벤트
            ("\r", 0.6),
            ("\r", 0.6),
            ("\r", 4.0),  # nothing locked: the advice table
            ("\r", 0.8),  # 결과 입력
            ("\r", 0.6),  # line 1: no target
            ("j", 0.4),
            ("\r", 0.6),  # line 2: 보공
            ("\r", 1.5),  # line 3: no target
            ("\r", 4.0),  # lock as advised
        ],
        6,
    ),
    # 그 외 장비, Lv.160, STR 1 / 공격력 3 / 올스탯 10 (prefilled), 목표 120: the README example.
    "chuop": Demo(
        "chuop",
        67,  # the result screen is 38 rows, 65 cells wide
        39,
        1.2,
        [
            ("j", 0.4),
            ("\r", 0.8),  # 그 외 장비
            ("jj", 0.4),
            ("\r", 0.8),  # Lv.160
            ("\r", 0.8),  # not a 데몬 어벤져
            ("1", 0.4),
            ("\r", 0.6),  # STR 1 = 1
            ("\r", 0.3),  # DEX, INT, LUK stay 0
            ("\r", 0.3),
            ("\r", 0.3),
            ("3", 0.4),
            ("\r", 0.6),  # 공격력 1 = 3
            ("\r", 0.3),  # 마력 stays 0
            ("\r", 0.8),  # 올스탯 1% = 10, prefilled
            ("120", 0.5),
            ("\r", 1.0),  # 목표 120: the result screen
        ],
        8,
    ),
}


def record(demo: Demo, screens: bool) -> list[list] | None:
    """The asciicast events of one run; None when the program exited before the script ended."""
    binary = str(ROOT / "target" / "release" / demo.binary)
    pid, fd = pty.fork()
    if pid == 0:
        os.environ.update(TERM="xterm-256color", COLORTERM="truecolor")
        os.execv(binary, [binary])
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", demo.rows, demo.cols, 0, 0))

    start = time.monotonic()
    decoder = codecs.getincrementaldecoder("utf-8")("replace")  # a char may span two reads
    events: list[list] = []
    alive = True

    def pump(seconds: float) -> None:
        nonlocal alive
        end = time.monotonic() + seconds
        while alive and (left := end - time.monotonic()) > 0:
            if select.select([fd], [], [], left)[0]:
                try:
                    data = os.read(fd, 65536)
                except OSError:  # EIO: the program exited and closed the pty
                    data = b""
                if not data:
                    alive = False
                    break
                text = decoder.decode(data)
                if text:
                    events.append([round(time.monotonic() - start, 4), "o", text])

    def show(label: str) -> None:
        text = "".join(event[2] for event in events)
        last = re.split(r"\x1b\[2J|\x1b\[H\x1b\[J", text)[-1]
        plain = re.sub(r"\x1b\[[0-9;?]*[A-Za-z]", "", last)
        print(f"===== after {label!r}\n" + "\n".join(plain.splitlines()[-60:]))

    pump(demo.first_wait)
    for keys, hold in demo.script:
        if not alive:
            break
        for key in keys:
            os.write(fd, key.encode())
            pump(KEY_GAP)
        pump(hold)
        if screens:
            show(keys)
    if alive:
        os.kill(pid, 9)  # stop on the last screen; agg holds the last frame
    os.waitpid(pid, 0)
    return events if alive else None


def main() -> None:
    args = [arg for arg in sys.argv[1:] if arg != "--screens"]
    screens = "--screens" in sys.argv
    if len(args) != 1 or args[0] not in DEMOS:
        sys.exit(f"usage: record-demo.py {{{','.join(DEMOS)}}} [--screens]")
    app, demo = args[0], DEMOS[args[0]]

    events = record(demo, screens)
    if events is None:
        sys.exit(f"{demo.binary} exited before the script ended")
    if screens:
        return

    cast = ROOT / "target" / f"demo-{app}.cast"
    with cast.open("w", encoding="utf-8") as out:
        out.write(json.dumps({"version": 2, "width": demo.cols, "height": demo.rows}) + "\n")
        out.writelines(json.dumps(event, ensure_ascii=False) + "\n" for event in events)
    gif = ROOT / "docs" / "demo" / f"{app}.gif"
    subprocess.run(
        ["agg", str(cast), str(gif), "--font-dir", str(ROOT / "assets" / "fonts"), "--font-family", "D2Coding"]
        + ["--font-size", str(FONT_SIZE), "--theme", theme(), "--last-frame-duration", str(demo.last_frame)],
        check=True,
    )
    print(gif.relative_to(ROOT))


if __name__ == "__main__":
    main()
