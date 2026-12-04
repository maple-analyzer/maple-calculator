# Recovering the exact probabilities

The official disclosure prints every option probability as a percentage rounded to four
decimals, so a grade column sums to 1 only to within about 6e-6. The underlying numbers are
integer weights over a per-column total, and the total is recoverable.

## The search

For a grade column with published probabilities $p_o$, find the smallest $N$ such that every
cell admits an integer numerator inside its rounding window and the numerators sum to $N$:

$$\left|\frac{n_o}{N} - p_o\right| \le 5 \times 10^{-7} \quad (\text{four decimals of percent} = \pm 0.00005\,\text{pp}), \qquad \sum_o n_o = N.$$

The window has width $N \cdot 10^{-6}$, so for $N$ in the low thousands at most one integer fits
each cell — the system is heavily overdetermined and a spurious solution is unlikely.
`tools/derive_weights.py` sweeps $N$ from 1 upward; `just weights` runs it.

## The result

Every column resolves, and cleanly:

| grade | `N` | factorization | options | published column sum |
| --- | ---: | --- | ---: | ---: |
| rare | 1156 | $2^2 \cdot 17^2$ | 28 | 99.99956% |
| epic | 1079 | $13 \cdot 83$ | 31 | 100.00060% |
| unique | 213 | $3 \cdot 71$ | 36 | 100.00040% |
| legendary | 1081 | $23 \cdot 47$ | 41 | 99.99930% |

Up to the search limit of 4,000,000 the only other solutions are `2N` and `3N`, so each `N`
is the unique primitive one. The weight vectors have gcd 1, so no column reduces further.

The numerators are conspicuously round, which is the real evidence that these are the
weights the game uses rather than a numerical coincidence:

```
rare       45×16  43×2   40×4   35×2   30×4                      = 1156
epic       45×4   42×12  30×11  20×2   15×1   10×1               = 1079
unique      9×4    8×12   6×4    5×2    4×9    3×2   2×2   1×1   =  213
legendary  45×4   35×12  25×9   20×11  10×1    8×2   5×2         = 1081
```

`unique` scaled by 5 gives 1065 with numerators 45/40/30/25/20/15/10/5 — the same pattern as
the other columns. The probabilities are identical either way, so `data/option_weight.csv`
stores the minimal 213.

## Denominators are per column

A common source of confusion: **there is no global denominator.** STR is `45/1156` at rare
and `9/213` at unique because those are different columns, each of which independently must
sum to 1. The four denominators are pairwise coprime, so a common denominator would be their
product, $\approx 2.8 \times 10^{11}$ — meaningless.

Individual cells do reduce (`9/213 = 3/71`), but storing reduced fractions per cell would
hide the property that matters, that the column sums to its own denominator. The weights are
therefore stored as plain integers whose column sum *is* the denominator, so verification is
one addition.

## Consequence: assumption A3 is retired

[domain.md §5](domain.md#5-rounding) previously assumed each column could be renormalized to
1.0 after loading, absorbing the published rounding. With exact weights the columns sum to 1
by construction, and `check.py` asserts it to 1e-15. The numbers move by about 1e-5 in
relative terms — expected costs shift by roughly 0.002% — so no conclusion drawn under A3
changes; the assumption simply is not needed any more.

`data/option_probability.csv` is kept unchanged as the audit copy of what was actually
disclosed. The loader checks every weight rounds back to its published cell and refuses to
run if one does not, which is what would catch a future disclosure revision that was applied
to only one of the two files.
