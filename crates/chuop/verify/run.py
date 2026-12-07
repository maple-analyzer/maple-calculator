"""Check the Rust numbers for every case in `verify/cases.csv` (docs/verify.md).

Run with `uv run python -m verify.run` after `cargo build --release`. Writes
`verify/results.md` and exits non-zero when a check fails.
"""

from __future__ import annotations

import csv
import subprocess
import sys
from pathlib import Path

from verify.exact import numerator_at_least, score_mass
from verify.game import SCALE, Case, Source, parse_case, sources
from verify.monte_carlo import simulate

ROOT = Path(__file__).resolve().parent.parent
BINARY = ROOT / "target" / "release" / "chuop"
RESULTS = ROOT / "verify" / "results.md"
N_USES = 4_000_000
SEED = 20261207
MAX_SIGMA = 4.0


def rust_curve(case: Case, out: Path) -> dict[str, list[tuple[int, int, int]]]:
    """Per source key, the exported (scaled score, numerator, denominator) rows."""
    subprocess.run(
        [BINARY, "export", *case.args.split(), f"out={out}"],
        check=True,
        capture_output=True,
    )
    lines = [
        line
        for line in out.read_text(encoding="utf-8").splitlines()
        if not line.startswith("#")
    ]
    rows: dict[str, list[tuple[int, int, int]]] = {}
    for row in csv.DictReader(lines):
        whole, _, frac = row["score"].partition(".")
        score = int(whole) * SCALE + int(frac.ljust(3, "0") or 0)
        rows.setdefault(row["source_key"], []).append(
            (score, int(row["numerator"]), int(row["denominator"]))
        )
    return rows


def check(
    case: Case, source: Source, rows: list[tuple[int, int, int]], seed: int
) -> tuple[str, bool]:
    """One results.md row and whether it passed."""
    mass, denominator = score_mass(case, source)
    # Every exported point must match, not just the target's.
    exact_ok = all(
        den == denominator and num == numerator_at_least(mass, score)
        for score, num, den in rows
    )
    numerator = numerator_at_least(mass, case.target)
    exported = next((num for score, num, _ in rows if score >= case.target), 0)
    exact_p = numerator / denominator
    simulated, error = simulate(case, source, N_USES, seed)
    sigma = abs(simulated - exact_p) / error if error > 0 else 0.0
    simulated_ok = sigma <= MAX_SIGMA
    # A target past the cutoff is not exported; then only the brute force and the simulation meet.
    cut = exported == 0 and numerator > 0
    verdict = "통과" if exact_ok and simulated_ok else "실패"
    cells = [
        source.name,
        f"{exact_p:.6%}",
        "생략됨" if cut else ("일치" if exact_ok else "불일치"),
        f"{simulated:.6%}",
        f"{error:.6%}",
        f"{sigma:.2f}",
        verdict,
    ]
    return "| " + " | ".join(cells) + " |", exact_ok and simulated_ok


def main() -> None:
    cases_path = ROOT / "verify" / "cases.csv"
    with cases_path.open(encoding="utf-8", newline="") as handle:
        cases = [parse_case(row["args"]) for row in csv.DictReader(handle)]
    lines = [
        "# 검증 결과",
        "",
        "`just verify` 가 쓰는 파일. 전수 계산은 Rust 가 내보낸 모든 점과 정수로 비교하고,",
        f"몬테카를로는 사용 {N_USES:,}회(시드 {SEED})를 흉내 내 표준오차의 {MAX_SIGMA:g}배 안인지 본다.",
    ]
    all_ok = True
    for number, case in enumerate(cases):
        rows = rust_curve(case, ROOT / "out" / "verify.csv")
        lines += [
            "",
            f"## `{case.args}`",
            "",
            "| 종류 | 정확한 확률 | 전수 계산 대조 | 몬테카를로 | 표준오차 | 차이 (σ) | 판정 |",
            "| --- | ---: | :---: | ---: | ---: | ---: | :---: |",
        ]
        for index, source in enumerate(sources()):
            line, ok = check(
                case, source, rows.get(source.key, []), SEED + 100 * number + index
            )
            lines.append(line)
            all_ok &= ok
    RESULTS.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{RESULTS.relative_to(ROOT)}: {'모두 통과' if all_ok else '실패 있음'}")
    sys.exit(0 if all_ok else 1)


if __name__ == "__main__":
    main()
