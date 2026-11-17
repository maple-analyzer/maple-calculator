"""Single entry point.

uv run python main.py                 interactive TUI
uv run python main.py trace ...       one-shot CLI (see `main.py trace --help`)
uv run python main.py check           solver self-checks
"""

import sys


def main() -> None:
    command, rest = (sys.argv[1], sys.argv[2:]) if len(sys.argv) > 1 else ("tui", [])
    sys.argv = [f"main.py {command}", *rest]
    if command == "tui":
        from scroll import tui

        tui.main()
    elif command == "trace":
        from scroll import cli

        cli.main()
    elif command == "check":
        from scroll import checks

        checks.main()
    else:
        raise SystemExit(f"unknown command {command!r}; use tui, trace or check")


if __name__ == "__main__":
    main()
