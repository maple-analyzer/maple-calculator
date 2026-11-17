"""The `trace` subcommand: one-shot calculation from flags. main.py owns the parser."""

import argparse

from rich.console import Console

from scroll import data
from scroll.config import ItemConfig, kind_labels, normalize_kind
from scroll.display import print_policy_grid, print_report
from scroll.report import DEFAULT_RULE_FAILURES, build_report, parse_state


def _kind(text: str) -> str:
    try:
        return normalize_kind(text)
    except ValueError as err:
        raise argparse.ArgumentTypeError(str(err)) from err


def add_arguments(parser: argparse.ArgumentParser) -> None:
    on_off = argparse.BooleanOptionalAction
    labels = ", ".join(kind_labels()).replace("%", "%%")  # argparse %-formats help
    parser.add_argument("part", choices=data.part_names(), help="부위 (data/parts.csv)")
    parser.add_argument("--level", type=int, required=True, help="아이템 레벨")
    parser.add_argument(
        "--kind",
        type=_kind,
        required=True,
        help=f"주문서 종류 ({labels}). 30, 30%%, 30%%작 모두 가능",
    )
    parser.add_argument("--fever", action=on_off, required=True, help="피버 타임")
    parser.add_argument(
        "--half",
        action=on_off,
        required=True,
        help="반값 이벤트 (모든 흔적 소모량 50%%)",
    )
    parser.add_argument(
        "--ark", action=on_off, required=True, help="아크 이노센트 사용"
    )
    parser.add_argument(
        "--bonus", type=float, default=0.0, help="손재주+강화의 달인, %%p (기본 0)"
    )
    parser.add_argument("--free-white", type=int, default=0, help="무료 순백 개수")
    parser.add_argument("--free-innocent", type=int, default=0, help="무료 이노 개수")
    parser.add_argument(
        "--state",
        default="0/0",
        metavar="성공/실패[/남은]",
        help="현재 상태, 예: 0/3 또는 0/3/5",
    )
    parser.add_argument(
        "--threshold",
        type=int,
        default=DEFAULT_RULE_FAILURES,
        help=f"비교용 단순 규칙: 실패가 이 횟수를 넘으면 초기화 (기본 {DEFAULT_RULE_FAILURES})",
    )


def run(args: argparse.Namespace) -> None:
    config = ItemConfig(
        part=args.part,
        level=args.level,
        kind=args.kind,
        fever=args.fever,
        half=args.half,
        ark=args.ark,
        bonus=args.bonus,
        free_whites=args.free_white,
        free_innocents=args.free_innocent,
    )
    try:
        state = parse_state(args.state, data.load_part(config.part).n_slots)
        report = build_report(config, state, args.threshold)
    except ValueError as err:
        raise SystemExit(str(err)) from err
    console = Console()
    print_report(console, report)
    print_policy_grid(console, report)
