# constraint-crdt

CRDT-backed constraint states for distributed fleet consensus.

## Core insight

CRDTs satisfy three algebraic laws (commutative, associative, idempotent).
Constraint satisfaction requires closure under lattice operations.
**These are the same algebraic structure — a semilattice.**

Extracted from [SmartCRDT](https://github.com/SuperInstance/SmartCRDT) and fused with [constraint-theory-core](https://github.com/SuperInstance/constraint-theory-core) semantics.

## Novel experiments

### 1. Bloom Filter CRDT — 27x compression for constraint membership
Instead of storing full constraint IDs, use a fixed-size bit array. Merge via bitwise OR (a semilattice). Zero false negatives. Measured FPR ~1-3% at a 1% target, 27x smaller than IDs of 32 bytes each.

```
n=  1000: FPR=0.030, space=  1200 bytes (27x compression)
n= 10000: FPR=0.009, space= 11984 bytes (27x compression)
n=100000: FPR=0.025, space=119816 bytes (27x compression)
```

Two filters must have the same size and hash count. If they do not, the merge gives a saturated filter that says "present" to everything.

### 2. Eisenstein-Geometric Gossip — lattice-distance peer selection
Instead of random gossip, sync with lattice-nearby nodes first. **This did not pay off.** On seed 42 it was 1.25x faster at 4 nodes. Over seeds 1 to 1000 it was slower at every size:

| Nodes | Random (mean rounds) | Geometric | Geometric faster / slower |
|---|---|---|---|
| 4 | 3.39 | 5.09 | 46 / 851 |
| 8 | 5.59 | 6.77 | 157 / 651 |
| 16 | 7.66 | 8.31 | 247 / 527 |
| 32 | 9.53 | 9.91 | 315 / 456 |

### 3. Time-Decay CRDT — old violations fade exponentially
Constraints weighted by recency: `weight = e^(-λ * age)`. Recent bursts spike, old data decays. Half-life configurable (30s to 1hr). Each node name must be written by one replica only.

### 4. Count-Min Sketch CRDT — fixed space for violation counting
Approximate frequency counting in about 109KB, whatever the number of distinct IDs. One replica never underestimates what it recorded. An estimate can be too high by about 0.1% of the *total* count, so rare items can have a large relative error. With only a few distinct IDs an exact map is far smaller.

Merge takes the max of each cell. It does **not** add up what different replicas counted: if one saw an item 100 times and another 75 other times, the merged estimate is 100, not 175.

## What merge keeps

- Counters, OR-Set, vector clock, Bloom filter: merge is checked for the three laws on every small state.
- OR-Set tags are `(node, sequence)`. Two live replicas must not share a node name, and a restarted node must load its old state before it adds again.
- Position: the lowest norm wins. A position you write later with a larger norm is undone by the next merge with a replica that still has the smaller one.
- `ConstraintDelta` can be generated and sent, but nothing applies it yet. A `Delta` gossip message updates only the clock. Sync sends the full state.

## Modules

| Module | Description |
|--------|-------------|
| `merge` | Semilattice join trait (C/A/I laws) |
| `state` | Composite CRDT |
| `counter` | G-Counter |
| `pncounter` | PN-Counter (increment + decrement) |
| `orset` | OR-Set (add-wins) |
| `eisenstein` | Lattice position register (lowest norm wins) |
| `tile` | PLATO tile CRDT |
| `vclock` | Vector clock |
| `delta` | Delta-state CRDTs |
| `merkle` | State hashes |
| `gossip` | Anti-entropy gossip |
| `simulation` | Deterministic network sim |
| `bloom` | **Bloom filter CRDT** (27x compression) |
| `geometric` | **Eisenstein-geometric gossip** |
| `decay` | **Time-decay CRDT** |
| `sketch` | **Count-Min sketch CRDT** (fixed space) |
| `ttl_crdt` | Constraints with a time to live |
| `plato` | HTTP client (feature-gated) |

## Benchmarks (Ryzen AI 9 HX 370)

Measured on version 0.2 and not repeated on that machine. Run `cargo run --release -- bench` for yours; on a busy 2-core cloud VM, full state merge took 68 µs.


| Operation | Latency | Throughput |
|-----------|---------|------------|
| G-Counter merge | 76 ns | 13.1M ops/s |
| Full state merge (50+50) | 12 µs | 82.8K ops/s |
| Vector clock compare | 369 ns | 2.7M ops/s |
| Delta generation | 76 ns | 13.2M ops/s |

## Tests

`cargo test` runs them: CRDT laws on every small state, replicas with old and repeated messages against a brute-force model, gossip convergence, simulation with loss, Bloom FPR, decay and sketch accuracy.

## License

MIT
