# scp-quorum-oracle

Dependency-free Rust exhaustive reference oracle for small Stellar
Consensus Protocol quorum systems (validated constructors refuse more
than 20 nodes or more than 3 quorum-set levels; the system fields are
private with read-only accessors, so an unvalidated system cannot be
built or mutated into one). Node identity is an
index; there is no StrKey, XDR, network, or live quorum-map reading.

Reads: quorum test, all/minimal quorums, disjoint pair, three-way
status (intersects / disjoint / no quorum), missing quorum sets,
liveness-critical nodes, single-overlap nodes, and validators repeated
across one quorum-set tree.

Bounds, plainly: this is a slow differential-testing oracle, never a
production or live-network checker. Self-inclusion in a slice is the
caller's modelling choice. The same node in separate inner sets can
help satisfy each of them. `single_overlap_nodes` scans minimal-
quorum pairs and can run long near 20 nodes when minimal quorums are
numerous. Planted small systems only; no claim about the live network.

Verification, with its own bounds: on 2026-12-17 the oracle was run
against a real stellar-core 30.0.0 binary's own
`check-quorum-intersection`, on both of core's engines, across 139
planted systems (n=1..8): 278/278 status agreements, and every split
pair core reported verified as a genuine disjoint quorum pair under
the oracle's enumeration. That command cannot express missing quorum
sets, so the NoQuorum leg and the liveness / single-overlap reads are
covered in-tree instead: `tests/missing_crosscheck.rs` checks them
against an independently written set-based reference over 800
generated systems (496 with missing sets, all three status outcomes
exercised). Core also accepts out-of-range validators that this
oracle refuses at construction; that difference is deliberate and
documented, not a disagreement. The cross-checks share the SCP
definitions with the oracle, so they catch representation and
missing-semantics faults, not a shared misreading of the protocol.

Tests: `cargo test --offline` (20 tests, all passing at staging;
see RUN-RECORD.md)

Licence: MIT (see LICENSE).
