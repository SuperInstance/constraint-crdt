# Changelog

## 0.6.0

Fixed
- Gossip never synced two nodes with equal totals: the state hash covered only totals and run-together constraint names. It now covers the whole state.
- A merge with any fresh node reset a written position to (0, 0).
- Position and tile merges were not commutative on ties.
- Bloom filters and sketches of different shape lost members or underestimated after a merge. They now merge to a saturated one.
- OR-Set: a tombstoned tag could bring a constraint back after `gc_tombstones`.
- `DecayCounter::record` with an older time moved the clock back, and a merge then dropped the event.
- TTL: expired constraints were counted as active again after emergence; `satisfied` was reset on every check; a NaN load never expired.
- Panics and overflows: extreme positions, large counts, empty filters and sketches, a clock behind `created_ns`, a one-node experiment.
- Simulation seed 0 never converged; a one-node run never reported convergence.
- A `Delta` gossip message no longer claims that it changed the state.

Changed
- `==` on `PNCounter`, `ConstraintORSet` and `DecayCounter` compares the whole state, not only the value.
- State hashes differ from 0.5, so mixed versions will not see each other as in sync.
- Bloom and sketch positions are computed in `u64` (same bits as before on 64-bit machines).
