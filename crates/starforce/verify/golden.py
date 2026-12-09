"""Write `tests/parity/cases.rs`: the Python numbers the Rust port must reproduce.

Run with `uv run python -m verify.golden` from `crates/starforce`.

- Expectations and the expected-cost policy for the comparison tables, plus 25–30성 targets
  and destroyed starts (exact fractions, printed to 17 significant digits).
- Lattice CDFs for the distribution cases, each rounding: the length the stop rule gave,
  `F` at sampled budgets, the truncated lattice mean and the exact lattice mean.
- Coupled ranges (`freedman`) on the split curve: the radii, and the refined answers for
  success chances and quantile budgets with their halvings and stop reasons.
- Fixed costs: the cases one sure path makes fixed, and one that is not.
"""

from __future__ import annotations

from pathlib import Path

from verify.budget import (
    cdf,
    choose_unit,
    compile_chain,
    curves,
    fixed_cost,
    lattice_mean,
    mean_from,
    quantile,
    roundings,
)
from verify.expect import evaluate, optimal
from verify.freedman import Refined, quantiles, radii, success
from verify.game import Case, build, load
from verify.run import ALL_EVENTS, COMPARE, DISTRIBUTIONS, EOK, FIXES, QUANTILES

OUT = Path(__file__).resolve().parent.parent / "tests" / "parity" / "cases.rs"
SAMPLES = 40  # sampled budgets per curve
EXTRA_EV = [
    Case(200, 12, 25, 3 * EOK),
    Case(200, 12, 27, 3 * EOK),
    Case(200, 12, 30, 3 * EOK),
    Case(250, 0, 30, 10 * EOK),
    Case(140, 22, 30, 1 * EOK, sunday=True, discount=True),
    Case(200, 21, 22, 3 * EOK, destroyed=True),
    Case(200, 25, 30, 3 * EOK, destroyed=True),
    Case(200, 17, 22, 3 * EOK, destroyed=True, recover={17: False}),
    Case(160, 15, 18, 2 * EOK, mvp="gold", pc_room=True, recovery_discount=True),
    Case(130, 10, 20, 1 * EOK, mvp="silver"),
]
# (case, unit or None for the chosen unit, compress)
EXTRA_DIST = [
    (Case(200, 0, 15, 3 * EOK), 1_000_000, True),
    (Case(200, 12, 22, 3 * EOK), None, False),
    (Case(200, 12, 25, 3 * EOK), 100_000_000, True),
]


# coupled ranges: the distribution cases plus the cases with first-try atoms
EXTRA_FREE = [
    Case(160, 22, 23, 2 * EOK),
    Case(200, 22, 25, 3 * EOK),
    Case(200, 26, 27, 3 * EOK),
]
FIXED = [
    Case(200, 5, 7, 3 * EOK, plus_one=True, sure_success=True),
    Case(250, 15, 16, 5 * EOK, sure_success=True),
    Case(200, 12, 22, 3 * EOK),
]


def rust_f64(x: float) -> str:
    return "f64::INFINITY" if x == float("inf") else repr(float(x))


def rust_bool(x: bool) -> str:
    return "true" if x else "false"


def fixes(m: dict[int, bool]) -> str:
    return "&[" + ", ".join(f"({s}, {rust_bool(v)})" for s, v in sorted(m.items())) + "]"


def case_spec(c: Case) -> str:
    return (
        f"Spec {{ level: {c.level}, start: {c.start}, target: {c.target}, spare: {c.spare}, "
        f"destroyed: {rust_bool(c.destroyed)}, sunday: {rust_bool(c.sunday)}, discount: {rust_bool(c.discount)}, "
        f'mvp: "{c.mvp}", pc_room: {rust_bool(c.pc_room)}, recovery_discount: {rust_bool(c.recovery_discount)}, '
        f"plus_one: {rust_bool(c.plus_one)}, sure_success: {rust_bool(c.sure_success)}, "
        f"protect: {fixes(dict(c.protect))}, recover: {fixes(dict(c.recover))} }}"
    )


def mask(stars) -> str:
    return f"{sum(1 << s for s in stars):#x}"


def ev_entry(c: Case) -> str:
    model = build(load(), c)
    p = optimal(model)
    s, _ = evaluate(model, p)
    return (
        f"    Ev {{ case: {case_spec(c)}, protect: {mask(p.protect)}, recover: {mask(p.recover)}, "
        f"cost: {float(s.cost)!r}, meso: {float(s.meso)!r}, spare_items: {float(s.spare_items)!r}, "
        f"destroyed: {float(s.destroyed)!r}, attempts: {float(s.attempts)!r}, sd: {s.sd!r} }},"
    )


def dist_entry(c: Case, unit: int | None, compress: bool) -> str:
    model = build(load(), c)
    p = optimal(model)
    s, _ = evaluate(model, p)
    rounded = roundings(model, p)
    chosen = choose_unit(s, rounded)
    unit = unit or chosen
    lattice = curves(model, p, unit, lead="up", compress=compress)
    steps = len(lattice["up"].start)
    entries = []
    for r in ("up", "down", "split"):
        curve = lattice[r]
        idx = sorted({round(i * (steps - 1) / (SAMPLES - 1)) for i in range(SAMPLES)})
        samples = ", ".join(f"({i}, {float(curve.start[i])!r})" for i in idx)
        want = lattice_mean(compile_chain(model, p, unit, r, compress))
        entries.append(
            f'            Lattice {{ rounding: "{r}", samples: &[{samples}], '
            f"mean_from: {mean_from(curve)!r}, lattice_mean: {want!r} }},"
        )
    return (
        f"    Dist {{ case: {case_spec(c)}, unit: {unit}, chosen_unit: {chosen}, rounded: {rounded!r}, "
        f"compress: {rust_bool(compress)}, steps: {steps},\n        curves: [\n" + "\n".join(entries) + "\n        ] },"
    )


def refined(x: str, r: Refined) -> str:
    return f'({x}, {rust_f64(r.lo)}, {rust_f64(r.hi)}, {r.halvings}, "{r.stop}")'


def free_entry(c: Case) -> str:
    model = build(load(), c)
    p = optimal(model)
    s, _ = evaluate(model, p)
    unit = choose_unit(s, roundings(model, p))
    first = cdf(model, p, unit, "split")
    rad = radii(model, p, unit)
    mean = float(s.cost)
    budgets = [int(mean / 2), int(mean), int(2 * mean)] + [quantile(first, q) for q in (0.05, 0.1, 0.25)]
    answers = success(model, p, first, rad, budgets)
    rows = quantiles(model, p, first, rad, list(QUANTILES))
    return (
        f"    Free {{ case: {case_spec(c)}, unit: {unit}, steps: {len(first.start)}, "
        f"a: &[{', '.join(rust_f64(a) for a in rad.a.values())}], tail: {rad.tail!r},\n"
        f"        success: &[{', '.join(refined(repr(float(b)), r) for b, r in zip(budgets, answers, strict=True))}],\n"
        f"        quantiles: &[{', '.join(refined(repr(q), r) for q, r in zip(QUANTILES, rows, strict=True))}] }},"
    )


def fixed_entry(c: Case) -> str:
    model = build(load(), c)
    cost = fixed_cost(evaluate(model, optimal(model))[0])
    return f"    Fixed {{ case: {case_spec(c)}, cost: {'None' if cost is None else f'Some({cost})'} }},"


def is_fixed(c: Case) -> bool:
    model = build(load(), c)
    return fixed_cost(evaluate(model, optimal(model))[0]) is not None


def main() -> None:
    evs = []
    for spare, extra in ((0, {}), (3 * EOK, {}), (3 * EOK, ALL_EVENTS)):
        for level, start, target in COMPARE:
            for fix in FIXES.values():
                evs.append(Case(level, start, target, spare, **extra, **fix))
    evs += EXTRA_EV
    dists = [(c, None, True) for c in DISTRIBUTIONS if not is_fixed(c)] + EXTRA_DIST
    lines = [
        "// Generated by `uv run python -m verify.golden` (crates/starforce). Do not edit.",
        "",
        "const EVS: &[Ev] = &[",
        *(ev_entry(c) for c in evs),
        "];",
        "",
        "const DISTS: &[Dist] = &[",
        *(dist_entry(*d) for d in dists),
        "];",
        "",
        "const FREE: &[Free] = &[",
        *(free_entry(c) for c in [c for c in DISTRIBUTIONS if not is_fixed(c)] + EXTRA_FREE),
        "];",
        "",
        "const FIXED: &[Fixed] = &[",
        *(fixed_entry(c) for c in FIXED),
        "];",
        "",
    ]
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("\n".join(lines))
    print(f"wrote {OUT} ({len(evs)} expectations, {len(dists)} distributions)")


if __name__ == "__main__":
    main()
