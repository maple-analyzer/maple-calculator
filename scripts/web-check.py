"""Open the built website in headless Firefox and look at it: page text and screenshots.

Maintainer tool; run with `just web-check` (system Python, standard library only). It serves
web/dist with `vite preview` and drives Firefox over Marionette. Both listen on 127.0.0.1 only,
on fixed ports, and both are stopped before the script returns.

    web-check.py                 # every page: text to target/web-check/<page>.txt, a screenshot
    web-check.py jh action.js    # run a script file on one page first (e.g. click something)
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
PAGES = ["jh", "chuop", "ability"]
WIDTHS = {"wide": 1280, "narrow": 420}


class Marionette:
    """The few Marionette commands needed, over its length-prefixed JSON protocol."""

    def __init__(self) -> None:
        self.sock = socket.create_connection(("127.0.0.1", MARIONETTE_PORT), timeout=60)
        self.next_id = 0
        self._read()  # the server's hello
        self.send("WebDriver:NewSession", {})

    def _read(self) -> object:
        size = b""
        while not size.endswith(b":"):
            size += self.sock.recv(1)
        left = int(size[:-1])
        data = b""
        while len(data) < left:
            data += self.sock.recv(left - len(data))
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


def wait_for_port(port: int) -> None:
    for _ in range(100):
        try:
            socket.create_connection(("127.0.0.1", port), timeout=0.2).close()
            return
        except OSError:
            time.sleep(0.2)
    sys.exit(f"nothing listening on 127.0.0.1:{port}")


def stop(process: subprocess.Popen) -> None:
    os.killpg(process.pid, signal.SIGTERM)
    process.wait(timeout=20)


def main() -> None:
    only, action = (sys.argv[1], Path(sys.argv[2]).read_text(encoding="utf-8")) if len(sys.argv) == 3 else (None, None)
    OUT.mkdir(parents=True, exist_ok=True)
    profile = OUT / "profile"
    shutil.rmtree(profile, ignore_errors=True)  # a kept profile could show a cached, older build
    profile.mkdir()
    (profile / "user.js").write_text(f'user_pref("marionette.port", {MARIONETTE_PORT});\n', encoding="utf-8")
    quiet = {"stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL, "start_new_session": True}
    server = subprocess.Popen(["npx", "--no-install", "vite", "preview"], cwd=ROOT / "web", **quiet)
    browser = subprocess.Popen(
        ["firefox", "--headless", "--no-remote", "--marionette", "--profile", str(profile)], **quiet
    )
    try:
        wait_for_port(SITE_PORT)
        wait_for_port(MARIONETTE_PORT)
        client = Marionette()
        for page in [only] if only else PAGES:
            for name, width in WIDTHS.items():
                client.send("WebDriver:SetWindowRect", {"width": width, "height": 1000})
                client.send("WebDriver:Navigate", {"url": "about:blank"})
                client.send("WebDriver:Navigate", {"url": f"{SITE}#/{page}"})
                for _ in range(50):  # the page draws after the wasm module has loaded
                    if client.script(
                        "return document.querySelector('main') !== null || document.querySelector('.error') !== null"
                    ):
                        break
                    time.sleep(0.1)
                if action:
                    client.script(action)
                if name == "wide":
                    text = client.script("return document.body.innerText")
                    (OUT / f"{page}.txt").write_text(str(text) + "\n", encoding="utf-8")
                shot = client.send("WebDriver:TakeScreenshot", {"full": True})
                (OUT / f"{page}-{name}.png").write_bytes(base64.b64decode(str(shot)))
            print(f"{page}: target/web-check/{page}.txt, {page}-wide.png, {page}-narrow.png")
    finally:
        stop(browser)
        stop(server)


if __name__ == "__main__":
    main()
