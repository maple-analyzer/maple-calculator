"""Check the Rust numbers for every case in `verify/cases.csv` (docs/verify.md).

Run with `uv run python -m verify.run` after `cargo build --release`. Writes
`verify/results.md` and exits non-zero when a check fails.
"""

from __future__ import annotations

import csv
import subprocess
import sys
from dataclasses import replace
from fractions import Fraction
from itertools import accumulate
from pathlib import Path

from verify.exact import numerator_at_least, score_mass
from verify.game import MAX_EXPECTED_USES, SCALE, Case, Source, parse_case, sources
from verify.monte_carlo import simulate

ROOT = Path(__file__).resolve().parent.parent
BINARY = ROOT.parent.parent / "target" / "release" / "chuop"  # the workspace builds into one target/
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
    lines = [line for line in out.read_text(encoding="utf-8").splitlines() if not line.startswith("#")]
    rows: dict[str, list[tuple[int, int, int]]] = {}
    for row in csv.DictReader(lines):
        score = int(Fraction(row["score"]) * SCALE)
        rows.setdefault(row["source_key"], []).append((score, int(row["numerator"]), int(row["denominator"])))
    return rows


def check(case: Case, source: Source, rows: list[tuple[int, int, int]], seed: int) -> tuple[str, bool]:
    """One results.md row and whether it passed."""
    mass, denominator = score_mass(case, source)
    scores = sorted(mass, reverse=True)
    at_least = dict(zip(scores, accumulate(mass[score] for score in scores)))
    # The export must hold exactly the scores within the cutoff, each with the same fraction:
    # a missing source or a dropped row fails just like a wrong number.
    expected = {
        score: (numerator, denominator)
        for score, numerator in at_least.items()
        if numerator * MAX_EXPECTED_USES >= denominator
    }
    exact_ok = len(rows) == len(expected) and all(expected.get(score) == (num, den) for score, num, den in rows)
    numerator = numerator_at_least(mass, case.target)
    exact_p = numerator / denominator
    simulated = simulate(case, source, N_USES, seed)
    # Standard error from the exact probability, so a simulation with no hits cannot pass
    # by reporting no spread. A goal that cannot happen (or always does) must match exactly.
    error = (exact_p * (1 - exact_p) / N_USES) ** 0.5
    if error > 0:
        sigma = abs(simulated - exact_p) / error
    else:
        sigma = 0.0 if simulated == exact_p else float("inf")
    simulated_ok = sigma <= MAX_SIGMA
    # A target past the cutoff has no exported row; the brute force still covers the rest.
    cut = 0 < numerator and numerator * MAX_EXPECTED_USES < denominator
    ok = exact_ok and simulated_ok
    cells = [
        source.name,
        f"{exact_p:.6%}",
        "불일치" if not exact_ok else ("일치 (목표는 생략됨)" if cut else "일치"),
        f"{simulated:.6%}",
        f"{error:.6%}",
        f"{sigma:.2f}",
        "통과" if ok else "실패",
    ]
    return "| " + " | ".join(cells) + " |", ok


def distinct_sources() -> list[Source]:
    """One source per distinct tier row, named after every source that has that row.

    Sources with equal rows are the same distribution; the export writes them once, under
    the first one's key (docs/tui.md § Export).
    """
    merged: dict[tuple[tuple[int, ...], tuple[int, ...]], Source] = {}
    for source in sources():
        row = (source.tiers, source.percents)
        twin = merged.get(row)
        merged[row] = replace(twin, name=f"{twin.name} / {source.name}") if twin else source
    return list(merged.values())


def main() -> None:
    cases_path = ROOT / "verify" / "cases.csv"
    with cases_path.open(encoding="utf-8", newline="") as handle:
        cases = [parse_case(row["args"]) for row in csv.DictReader(handle)]
    lines = [
        "# 검증 결과",
        "",
        "`just verify`가 쓰는 파일이에요. 전수 계산은 Rust가 내보낸 모든 점과 정수로 비교하고,",
        f"몬테카를로는 사용 {N_USES:,}회(시드 {SEED})를 흉내 내 표준오차의 {MAX_SIGMA:g}배 안인지 봐요.",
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
        distinct = distinct_sources()
        # Nothing may be exported under any other key (e.g. a twin written a second time).
        all_ok &= set(rows) <= {source.key for source in distinct}
        for index, source in enumerate(distinct):
            line, ok = check(case, source, rows.get(source.key, []), SEED + 100 * number + index)
            lines.append(line)
            all_ok &= ok
    RESULTS.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{RESULTS.relative_to(ROOT)}: {'모두 통과' if all_ok else '실패 있음'}")
    sys.exit(0 if all_ok else 1)


if __name__ == "__main__":
    main()
