"""Python checks of the star force model. The lattice DP does many tiny numpy products, which
multithreaded BLAS only slows down, so BLAS is held to one thread before numpy loads."""

import os

for _name in ("OPENBLAS_NUM_THREADS", "OMP_NUM_THREADS", "MKL_NUM_THREADS"):
    os.environ.setdefault(_name, "1")
