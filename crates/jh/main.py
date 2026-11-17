"""Single entry point. With no command it opens the TUI.

uv run python main.py                 interactive TUI
uv run python main.py trace ...       one-shot calculation (main.py trace --help)
uv run python main.py check           solver self-checks
"""

import argparse

from scroll import checks, cli, tui


def main() -> None:
    parser = argparse.ArgumentParser(
        prog="main.py", description="주문의 흔적 최적 전략과 기대 소모량"
    )
    commands = parser.add_subparsers(dest="command", title="commands")
    commands.add_parser("tui", help="대화형 (명령을 생략하면 이것)")
    cli.add_arguments(commands.add_parser("trace", help="인자로 한 번에 계산"))
    commands.add_parser("check", help="계산기 자체 검증")
    args = parser.parse_args()

    if args.command == "trace":
        cli.run(args)
    elif args.command == "check":
        checks.main()
    else:
        tui.main()


if __name__ == "__main__":
    main()
