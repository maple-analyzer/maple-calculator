"""Record the lock guide for docs/demo.gif: run it in a pty, type a fixed key script, and
write the output as an asciicast v2 file that `agg` turns into a GIF.

Standard library only; `just demo-gif` runs it with `uv run python`.

    usage: record-demo.py BINARY OUT.cast [--screens]

`--screens` prints the screen (ANSI stripped) after every step instead, to tune the script.
"""

import codecs
import fcntl
import json
import os
import pty
import re
import select
import struct
import sys
import termios
import time

COLS, ROWS = 116, 37  # the advice table is 115 cells wide, the first one 36 rows
FIRST_WAIT = 1.5  # seconds on the first screen

# (keys, seconds to hold the screen afterwards); \r is Enter
SCRIPT: list[tuple[str, float]] = [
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
]


def main() -> None:
    binary, out_path = sys.argv[1], sys.argv[2]
    screens = "--screens" in sys.argv
    pid, fd = pty.fork()
    if pid == 0:
        os.environ.update(TERM="xterm-256color", COLORTERM="truecolor")
        os.execv(binary, [binary])
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", ROWS, COLS, 0, 0))

    start = time.monotonic()
    # incremental: one character may span two reads
    decoder = codecs.getincrementaldecoder("utf-8")("replace")
    events: list[list] = []

    alive = True

    def pump(seconds: float) -> None:
        nonlocal alive
        end = time.monotonic() + seconds
        while alive and (left := end - time.monotonic()) > 0:
            if select.select([fd], [], [], left)[0]:
                try:
                    data = os.read(fd, 65536)
                except OSError:  # EIO: the guide exited and closed the pty
                    data = b""
                if not data:
                    alive = False
                    print("the guide exited before the script ended", file=sys.stderr)
                    break
                text = decoder.decode(data)
                if text:
                    events.append([round(time.monotonic() - start, 4), "o", text])

    def show(label: str) -> None:
        text = "".join(e[2] for e in events)
        last = re.split(r"\x1b\[2J|\x1b\[H\x1b\[J", text)[-1]
        plain = re.sub(r"\x1b\[[0-9;?]*[A-Za-z]", "", last)
        print(f"===== after {label!r}\n" + "\n".join(plain.splitlines()[-60:]))

    pump(FIRST_WAIT)
    for keys, hold in SCRIPT:
        if not alive:
            break
        for key in keys:
            os.write(fd, key.encode())
            pump(0.12)
        pump(hold)
        if screens:
            show(keys)
    if alive:
        os.kill(pid, 9)  # stop on the last screen; agg holds the last frame
    os.waitpid(pid, 0)
    if not alive:
        sys.exit(1)  # write no cast, so `just demo-gif` stops before agg

    if not screens:
        with open(out_path, "w", encoding="utf-8") as out:
            out.write(json.dumps({"version": 2, "width": COLS, "height": ROWS}) + "\n")
            out.writelines(
                json.dumps(event, ensure_ascii=False) + "\n" for event in events
            )


if __name__ == "__main__":
    main()
