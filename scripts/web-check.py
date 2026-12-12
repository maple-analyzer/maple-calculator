"""Open the built website in headless Firefox and look at it: page text and screenshots.

Maintainer tool; run with `just web-check` (system Python, standard library only). It serves
web/dist with `vite preview` and drives Firefox over Marionette. Both listen on 127.0.0.1 only,
on fixed ports, and both are stopped before the script returns.

    web-check.py                 # every page: text to target/web-check/<page>.txt, a screenshot
    web-check.py scroll              # one page
    web-check.py scroll action.js    # run a script file on that page first (e.g. click something)

A preview server already on the port (`just web-preview`) is used and left running.
"""

import base64
import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "target" / "web-check"
SITE_PORT = 41573  # web/vite.config.ts
SITE = f"http://127.0.0.1:{SITE_PORT}/maple-calculator/"
MARIONETTE_PORT = 41828  # set in the profile below; Firefox binds it to loopback only
PAGES = ["scroll", "chuop", "ability", "starforce", "hexa"]  # web/src/main.ts
WIDTHS = {"wide": 1280, "narrow": 420}
TEXT_WIDTH = "wide"  # the width the page text is read at
READY = "return document.querySelector('main') !== null || document.querySelector('.error') !== null"
# A page that solves only when its button is pressed (starforce, hexa) gets it pressed once, before
# any action; it marks its result busy until the answer is in.
PRESS = "document.querySelector('.calculate')?.click()"
SETTLED = "return document.querySelector('.result.busy') === null"
# The web font comes from a CDN after the page has drawn; a screenshot taken before it arrives
# shows the fallback font. Its style sheet is switched on when it arrives (web/index.html), and
# reading a size then lays the page out, which is what starts the font's download. Without a
# network the sheet never arrives: the fallback font is shot after FONT_PATIENCE ms.
FONT_PATIENCE = 5000
FONTS_READY = f"""
return new Promise((done) => {{
  const started = Date.now();
  const wait = () => {{
    if (document.querySelector('link[media="print"]') && Date.now() - started < {FONT_PATIENCE}) return setTimeout(wait, 50);
    document.body.offsetHeight;
    document.fonts.ready.then(() => done(true));
  }};
  wait();
}});
"""


class Marionette:
    """The few Marionette commands needed, over its length-prefixed JSON protocol."""

    def __init__(self) -> None:
        self.sock = socket.create_connection(("127.0.0.1", MARIONETTE_PORT), timeout=60)
        self.next_id = 0
        self._read()  # the server's hello
        self.send("WebDriver:NewSession", {})

    def _take(self, size: int) -> bytes:
        data = self.sock.recv(size)
        if not data:  # recv gives b"" for ever once Firefox has gone
            raise ConnectionError("Firefox closed the Marionette connection")
        return data

    def _read(self) -> object:
        size = b""
        while not size.endswith(b":"):
            size += self._take(1)
        left = int(size[:-1])
        data = b""
        while len(data) < left:
            data += self._take(left - len(data))
        return json.loads(data)

    def send(self, command: str, params: dict) -> object:
        self.next_id += 1
        message = json.dumps([0, self.next_id, command, params])
        self.sock.sendall(f"{len(message.encode())}:{message}".encode())
        _, _, error, result = self._read()
        if error:
            raise RuntimeError(f"{command}: {error}")
        return result.get("value") if isinstance(result, dict) and "value" in result else result

    def script(self, source: str) -> object:
        return self.send("WebDriver:ExecuteScript", {"script": source, "args": []})


def listening(port: int) -> bool:
    try:
        socket.create_connection(("127.0.0.1", port), timeout=0.2).close()
        return True
    except OSError:
        return False


def wait_for_port(port: int) -> None:
    for _ in range(100):
        if listening(port):
            return
        time.sleep(0.2)
    sys.exit(f"nothing listening on 127.0.0.1:{port}")


def stop(process: subprocess.Popen) -> None:
    """End the process and everything it started; never raises, so the next one is stopped too."""
    for sign in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(process.pid, sign)
            process.wait(timeout=20)
            return
        except ProcessLookupError:
            return
        except subprocess.TimeoutExpired:
            continue


def look(client: Marionette, pages: list[str], action: str | None) -> None:
    for page in pages:
        for name, width in WIDTHS.items():
            client.send("WebDriver:SetWindowRect", {"width": width, "height": 1000})
            client.send("WebDriver:Navigate", {"url": "about:blank"})
            client.send("WebDriver:Navigate", {"url": f"{SITE}#/{page}"})
            for _ in range(50):  # the page draws after the wasm module has loaded
                if client.script(READY):
                    break
                time.sleep(0.1)
            else:
                sys.exit(f"{page}: the page did not draw")
            client.script(PRESS)
            if action:
                client.script(action)
            for _ in range(300):
                if client.script(SETTLED):
                    break
                time.sleep(0.1)
            else:
                sys.exit(f"{page}: the result was still being solved after 30 s")
            client.script(FONTS_READY)
            if name == TEXT_WIDTH:
                text = client.script("return document.body.innerText")
                (OUT / f"{page}.txt").write_text(str(text) + "\n", encoding="utf-8")
            shot = client.send("WebDriver:TakeScreenshot", {"full": True})
            (OUT / f"{page}-{name}.png").write_bytes(base64.b64decode(str(shot)))
        print(f"{page}: target/web-check/{page}.txt, " + ", ".join(f"{page}-{name}.png" for name in WIDTHS))


def main() -> None:
    args = sys.argv[1:]
    if len(args) > 2 or (args and args[0] not in PAGES):
        sys.exit(f"usage: web-check.py [{'|'.join(PAGES)} [action.js]]")
    pages = args[:1] or PAGES
    action = Path(args[1]).read_text(encoding="utf-8") if len(args) == 2 else None

    OUT.mkdir(parents=True, exist_ok=True)
    profile = OUT / "profile"
    shutil.rmtree(profile, ignore_errors=True)  # a kept profile could show a cached, older build
    profile.mkdir()
    (profile / "user.js").write_text(f'user_pref("marionette.port", {MARIONETTE_PORT});\n', encoding="utf-8")
    quiet = {"stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL, "start_new_session": True}

    started: list[subprocess.Popen] = []
    try:
        if listening(SITE_PORT):
            # `just web-preview` left running by hand serves the same web/dist; it is not ours to stop.
            print(f"127.0.0.1:{SITE_PORT} is already serving; using it and leaving it running")
        else:
            started.append(subprocess.Popen(["npx", "--no-install", "vite", "preview"], cwd=ROOT / "web", **quiet))
        browser = ["firefox", "--headless", "--no-remote", "--marionette", "--profile", str(profile)]
        started.append(subprocess.Popen(browser, **quiet))
        wait_for_port(SITE_PORT)
        wait_for_port(MARIONETTE_PORT)
        look(Marionette(), pages, action)
    finally:
        for process in reversed(started):
            stop(process)


if __name__ == "__main__":
    main()
