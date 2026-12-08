"""Record the TUI for docs/demo.gif: run it in a pty, press Enter on a schedule, and
write the output as an asciicast v2 file that `agg` turns into a GIF.

Standard library only; run with the system python3 (see `just demo-gif`).

    usage: record-demo.py BINARY OUT.cast
"""

import codecs
import fcntl
import json
import os
import pty
import select
import struct
import sys
import termios
import time

COLS, ROWS = 74, 47  # the result screen for 방어구 is 46 rows, 72 cells wide
FIRST_WAIT = 1.2  # seconds on the first question before the first Enter
GAP = 0.8  # seconds between Enters
PRESSES = 12  # every question answered with its first option


def main() -> None:
    binary, out_path = sys.argv[1], sys.argv[2]
    pid, fd = pty.fork()
    if pid == 0:
        os.environ.update(TERM="xterm-256color", COLORTERM="truecolor")
        os.execv(binary, [binary])
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", ROWS, COLS, 0, 0))

    start = time.monotonic()
    decoder = codecs.getincrementaldecoder("utf-8")("replace")  # a char may span two reads
    events: list[list] = []

    def pump(seconds: float) -> None:
        end = time.monotonic() + seconds
        while (left := end - time.monotonic()) > 0:
            if select.select([fd], [], [], left)[0]:
                text = decoder.decode(os.read(fd, 65536))
                if text:
                    events.append([round(time.monotonic() - start, 4), "o", text])

    pump(FIRST_WAIT)
    for _ in range(PRESSES):
        os.write(fd, b"\r")
        pump(GAP)
    os.kill(pid, 9)  # stop on the result screen; agg holds the last frame

    with open(out_path, "w", encoding="utf-8") as out:
        out.write(json.dumps({"version": 2, "width": COLS, "height": ROWS}) + "\n")
        for event in events:
            out.write(json.dumps(event, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
