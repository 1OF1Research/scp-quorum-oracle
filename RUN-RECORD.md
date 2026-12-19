# Run record — scp-quorum-oracle staged publish tree

Staged 2026-12-19 (quiet climb, CRYPTO lane) from the adopted tree at
`zpop-opportunity-scout/shelf-2026-12-16-0321/slice-b-work/p532-adopted`
(adopted tree itself untouched). Changes made only in this staged tree:

1. `tests/missing_crosscheck.rs` added — independent set-based
   cross-check of the missing-set / three-way-status / liveness /
   single-overlap legs (the legs the stellar-core differential could
   not reach). See the file header for its own stated bound.
2. `Cargo.toml`: licence field Apache-2.0 → MIT, matching the house
   MIT LICENSE file in this tree (sha256
   036f92ae32be6d9bdc6f08276f278c43f9f0141ef1f1bba5484e2a74b0dc6e60,
   the same file carried by the sibling tool repos) and the licence
   packet recorded on shelf row P532.
3. `README.md`: the stale bound claiming the oracle "has not been run
   against stellar-core" replaced with the 2026-12-17 stellar-core
   30.0.0 differential (278/278 agreements, 139 planted systems) and
   its bounds; licence section added.
4. `LICENSE` added (house MIT, as above).

## Fresh runs in this tree (2026-12-19, this VM, cargo --offline)

- `cargo test --offline` — exit 0, **20/20 passed** across six suites
  (13 lib + closed_form 1 + differential 1 + missing_and_critical 2 +
  missing_crosscheck 1 + sealed 2). The adopted tree's recorded green
  was 19/19; the +1 is the new cross-check.
- Cross-check coverage (printed by the test): 800 generated systems —
  496 with missing quorum sets, 182 NoQuorum, 222 Disjoint,
  396 Intersects, 266 three-level nested shapes. Zero disagreements
  on quorums, minimal quorums, three-way status, the intersection
  flag, liveness-critical nodes, or single-overlap nodes.

## Sensitivity

- The cross-check reference is written from the same SCP definitions
  as the oracle (the standing caveat of the in-tree differential): it
  catches mask/representation and missing-semantics faults, not a
  shared misreading of SCP. The external anchor for the definitions
  remains the stellar-core 30.0.0 differential of 2026-12-17.
- Generator bound: n = 2..=7, thresholds uniform per level, missing
  masks sampled at 1/3 per node (never total). Larger or adversarially
  shaped systems are outside this run's evidence.
