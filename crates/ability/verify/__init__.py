"""Checks of the lock guide against the real game, outside the shipped program.

`verify.exact` solves the board-remembering game exactly and checks it with the Bellman
equations; `verify.simulate` plays the real game on the GPU with JAX. See docs/verify.md.
"""
