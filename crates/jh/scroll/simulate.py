"""Monte Carlo replay of a solved policy, used only to cross-check the DP."""

import numpy as np

from scroll.solver import (
    COMPONENTS,
    INNOCENT_FREE,
    INNOCENT_PAID,
    SCROLL,
    WHITE_FREE,
    WHITE_PAID,
    Solution,
    State,
)


def run_once(solution: Solution, start: State, rng: np.random.Generator) -> np.ndarray:
    params = solution.params
    used = np.zeros(len(COMPONENTS))
    succ, fail = start
    free_whites, free_innocents = params.free_whites, params.free_innocents
    while True:
        action = solution.levels[(free_whites, free_innocents)].actions[(succ, fail)]
        if action == "done":
            return used
        if action == "attempt":
            used[SCROLL] += params.scroll_cost
            if rng.random() < params.success_rate:
                succ += 1
            else:
                fail += 1
        elif action == "white":
            if free_whites > 0:
                free_whites -= 1
                used[WHITE_FREE] += 1
            else:
                used[WHITE_PAID] += 1
            fail -= 1
        else:
            if free_innocents > 0:
                free_innocents -= 1
                used[INNOCENT_FREE] += 1
            else:
                used[INNOCENT_PAID] += 1
            succ, fail = 0, 0


def run_many(
    solution: Solution, start: State, n_runs: int, seed: int = 0
) -> tuple[np.ndarray, np.ndarray]:
    """Mean and standard error of each component over n_runs replays."""
    rng = np.random.default_rng(seed)
    samples = np.stack([run_once(solution, start, rng) for _ in range(n_runs)])
    return samples.mean(axis=0), samples.std(axis=0, ddof=1) / np.sqrt(n_runs)
