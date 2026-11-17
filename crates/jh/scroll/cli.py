"""One-shot CLI, reached via `just trace`. Example: `just trace 방어구 --level 160 --kind 30 --no-fever --no-half --no-ark`."""

import argparse

from rich.console import Console

from scroll import data
from scroll.config import ItemConfig, kind_labels, normalize_kind
from scroll.display import print_policy_grid, print_report
from scroll.report import build_report, parse_state


def _kind(text: str) -> str:
    try:
        return normalize_kind(text)
    except ValueError as err:
        raise argparse.ArgumentTypeError(str(err)) from err


def _parse() -> argparse.Namespace:
    on_off = argparse.BooleanOptionalAction
    parser = argparse.ArgumentParser(description="주문의 흔적 최적 전략과 기대 소모량")
    parser.add_argument("part", choices=["방어구", "무기"])
    parser.add_argument(
        "--모자", dest="hat", action="store_true", help="방어구 중 모자"
    )
    parser.add_argument(
        "--장갑", dest="glove", action="store_true", help="방어구 중 장갑"
    )
    parser.add_argument("--level", type=int, required=True, help="아이템 레벨")
    parser.add_argument(
        "--kind",
        type=_kind,
        required=True,
        help=f"주문서 종류 ({', '.join(kind_labels())}). 30, 30%, 30%작 모두 가능".replace(
            "%", "%%"
        ),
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
        default=4,
        help="비교용 규칙: 이 횟수를 넘게 실패하면 초기화 (기본 4)",
    )
    return parser.parse_args()


def _part_name(args: argparse.Namespace) -> str:
    if args.part == "무기":
        if args.hat or args.glove:
            raise SystemExit("무기에는 --모자/--장갑을 쓸 수 없음")
        return "무기"
    if args.hat and args.glove:
        raise SystemExit("--모자와 --장갑은 같이 쓸 수 없음")
    return "모자" if args.hat else "장갑" if args.glove else "방어구"


def main() -> None:
    args = _parse()
    config = ItemConfig(
        part=_part_name(args),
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


if __name__ == "__main__":
    main()
