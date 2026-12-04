"""Monte Carlo check of the lock guide in the real game, on the GPU (`just verify-sim`).

Per goal in `verify.cases`: play the guide's policy for many episodes with JAX and
compare the mean cost with the exact value of that policy in the real game
(`verify.game`). Exits non-zero when they disagree by more than `Z_FAIL` standard errors,
or when the simulation reaches a (lock set, shown) pair the policy does not cover.

    JAX_PLATFORMS=cuda uv run python -m verify.simulate [--episodes N] [--seed S]
"""

from __future__ import annotations

import argparse
import math
import sys
import time

import jax

from verify.cases import CASES
from verify.game import Game
from verify.sim.kernel import Totals, make_play, run
from verify.sim.tables import build_tables

Z_FAIL = 4.0  # |z| above this fails; 95% intervals are printed for reading
LANES = 1 << 16  # more lanes do not run faster on this kernel
EPISODES_PER_LANE = 4  # per batch; each lane plays them to completion


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Monte Carlo check of the lock guide in the real game"
    )
    parser.add_argument(
        "--episodes",
        type=float,
        default=1e6,
        help="per goal (rounded up to whole batches)",
    )
    parser.add_argument("--seed", type=int, default=0)
    args = parser.parse_args()
    print(f"JAX on {jax.devices()[0]}")

    failed = False
    for index, case in enumerate(CASES):
        tables = build_tables(case)
        exact = Game(case.problem, case.price).solve(fixed=case.solution.policy)
        play = make_play(tables, LANES, EPISODES_PER_LANE)
        key = jax.random.fold_in(jax.random.key(args.seed), index)
        total: Totals | None = None
        batches = max(1, math.ceil(args.episodes / (LANES * EPISODES_PER_LANE)))
        start = time.monotonic()
        for b in range(batches):
            part = run(
                tables, jax.random.fold_in(key, b), LANES, EPISODES_PER_LANE, play
            )
            total = part if total is None else total.merge(part)
        assert total is not None
        n = total.episodes
        mean = total.cost_sum / n
        sd = math.sqrt(max(total.cost_sq / n - mean * mean, 0.0) * n / (n - 1))
        se = sd / math.sqrt(n)
        z = (mean - exact) / se
        ok = abs(z) <= Z_FAIL and total.off_policy == 0
        failed |= not ok
        resets = total.resets.sum() / n
        print(f"\n{case.name} ({case.chart.reset_type}, 반값 이벤트, 메소 환산)")
        print(
            f"  episodes                      {n:>18,}   ({time.monotonic() - start:.0f}s)"
        )
        print(
            f"  simulated mean                {mean:>18,.0f} ± {1.96 * se:,.0f} (95%)"
        )
        print(f"  exact, guide policy           {exact:>18,.0f}")
        print(f"  guide's estimate              {case.solution.start:>18,.0f}")
        print(f"  mean resets                   {resets:>18,.1f}")
        print(
            f"  [{'ok  ' if ok else 'FAIL'}] simulation vs exact           "
            f"{mean / exact - 1:+.4%}  (z = {z:+.2f}, ±{1.96 * se / exact:.4%} at 95%)"
            + (f", {total.off_policy} off-policy steps" if total.off_policy else "")
        )
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
