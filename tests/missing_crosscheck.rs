//! Independent cross-check for the legs the stellar-core differential
//! could not reach: systems built with `Fbas::with_missing` (a missing
//! quorum set is untestable through core's `check-quorum-intersection`),
//! the three-way `status()` including NoQuorum, and the liveness /
//! single-overlap reads. The reference here is written from the SCP
//! definitions over `BTreeSet`s and shares no code with the oracle's
//! mask walk or its subset DP. It catches representation and
//! missing-semantics faults, not a shared misreading of SCP.
use scp_quorum_oracle::*;
use std::collections::BTreeSet;

fn sat(q: &QuorumSet, s: &BTreeSet<usize>) -> bool {
    let c = q.validators.iter().filter(|v| s.contains(v)).count()
        + q.inner.iter().filter(|i| sat(i, s)).count();
    c >= q.threshold as usize
}

/// Reference quorums straight from the definition: a non-empty set that
/// contains no missing node and satisfies the quorum set of each member.
fn quorums_ref(f: &Fbas) -> BTreeSet<u32> {
    let n = f.sets().len();
    let mut out = BTreeSet::new();
    for m in 1..(1u32 << n) {
        if m & f.missing() != 0 {
            continue;
        }
        let s: BTreeSet<usize> = (0..n).filter(|i| m >> i & 1 == 1).collect();
        if s.iter().all(|&i| sat(&f.sets()[i], &s)) {
            out.insert(m);
        }
    }
    out
}

fn status_ref(f: &Fbas, qs: &BTreeSet<u32>) -> Status {
    if qs.is_empty() {
        return Status::NoQuorum;
    }
    for &a in qs {
        for &b in qs {
            if a & b == 0 {
                return Status::Disjoint(a, b);
            }
        }
    }
    Status::Intersects
}

struct Rng(u64);
impl Rng {
    fn n(&mut self, m: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % m
    }
    fn subset(&mut self, n: usize) -> Vec<usize> {
        let mut vs: Vec<usize> = (0..n).filter(|_| self.n(2) == 0).collect();
        if vs.is_empty() {
            vs.push(self.n(n as u64) as usize);
        }
        vs
    }
    /// One quorum set: flat, two-level nested, or three-level mixed,
    /// always inside the validated constructors' bounds.
    fn qset(&mut self, n: usize, shape: u64) -> QuorumSet {
        match shape {
            0 => {
                let vs = self.subset(n);
                QuorumSet::flat(1 + self.n(vs.len() as u64) as u32, vs)
            }
            1 => {
                let a = {
                    let vs = self.subset(n);
                    QuorumSet::flat(1 + self.n(vs.len() as u64) as u32, vs)
                };
                let b = {
                    let vs = self.subset(n);
                    QuorumSet::flat(1 + self.n(vs.len() as u64) as u32, vs)
                };
                QuorumSet {
                    threshold: 1 + self.n(2) as u32,
                    validators: vec![],
                    inner: vec![a, b],
                }
            }
            _ => {
                // Three levels: top mixes own validators with one inner
                // set that itself carries an inner set (depth 3 total).
                let leaf = {
                    let vs = self.subset(n);
                    QuorumSet::flat(1 + self.n(vs.len() as u64) as u32, vs)
                };
                let mid = {
                    let vs = self.subset(n);
                    QuorumSet {
                        threshold: 1 + self.n(2) as u32,
                        validators: vs,
                        inner: vec![leaf],
                    }
                };
                let vs = self.subset(n);
                let members = vs.len() + 1;
                QuorumSet {
                    threshold: 1 + self.n(members as u64) as u32,
                    validators: vs,
                    inner: vec![mid],
                }
            }
        }
    }
}

#[test]
fn missing_and_status_crosscheck() {
    let mut r = Rng(0x5eed_2026_1219);
    let (mut with_missing, mut no_quorum, mut disjoint, mut intersects, mut deep) =
        (0u32, 0u32, 0u32, 0u32, 0u32);
    for case in 0..800u32 {
        let n = 2 + r.n(6) as usize; // 2..=7 nodes
        let shape = case as u64 % 3;
        if shape == 2 {
            deep += 1;
        }
        let sets: Vec<QuorumSet> = (0..n).map(|_| r.qset(n, shape)).collect();
        // Missing mask: none on every 4th case, otherwise a random
        // non-total subset (at least one node keeps its set).
        let miss: u32 = if case % 4 == 0 {
            0
        } else {
            let mut m = 0u32;
            for i in 0..n {
                if r.n(3) == 0 {
                    m |= 1 << i;
                }
            }
            if m.count_ones() as usize >= n {
                m &= !(1 << r.n(n as u64));
            }
            m
        };
        let f = if miss == 0 {
            Fbas::new(sets).unwrap()
        } else {
            with_missing += 1;
            let opt: Vec<Option<QuorumSet>> = sets
                .into_iter()
                .enumerate()
                .map(|(i, q)| if miss >> i & 1 == 1 { None } else { Some(q) })
                .collect();
            Fbas::with_missing(opt).unwrap()
        };
        assert_eq!(f.missing(), miss, "missing mask case {case}");

        let expect = quorums_ref(&f);
        assert_eq!(
            f.quorums().into_iter().collect::<BTreeSet<_>>(),
            expect,
            "quorums case {case}"
        );
        let exp_min: BTreeSet<u32> = expect
            .iter()
            .copied()
            .filter(|q| !expect.iter().any(|o| o != q && o & q == *o))
            .collect();
        assert_eq!(
            f.minimal_quorums().into_iter().collect::<BTreeSet<_>>(),
            exp_min,
            "minimal case {case}"
        );

        // Three-way status, the leg with no external check before now.
        match (f.status(), status_ref(&f, &expect)) {
            (Status::NoQuorum, Status::NoQuorum) => no_quorum += 1,
            (Status::Intersects, Status::Intersects) => intersects += 1,
            (Status::Disjoint(a, b), Status::Disjoint(..)) => {
                disjoint += 1;
                assert!(expect.contains(&a) && expect.contains(&b) && a & b == 0,
                    "disjoint pair validity case {case}");
            }
            (got, want) => panic!("status case {case}: got {got:?} want {want:?}"),
        }
        assert_eq!(
            f.has_quorum_intersection(),
            matches!(f.status(), Status::Intersects),
            "intersection flag case {case}"
        );

        // Liveness-critical: every reference quorum contains the node.
        let exp_crit: Vec<usize> = if expect.is_empty() {
            Vec::new()
        } else {
            (0..n)
                .filter(|&g| expect.iter().all(|q| q >> g & 1 == 1))
                .collect()
        };
        assert_eq!(f.liveness_critical(), exp_crit, "critical case {case}");

        // Single-overlap nodes from reference minimal-quorum pairs.
        let mut exp_over = BTreeSet::new();
        let mins: Vec<u32> = exp_min.iter().copied().collect();
        for (i, &a) in mins.iter().enumerate() {
            for &b in &mins[i + 1..] {
                let both = a & b;
                if both.count_ones() == 1 {
                    exp_over.insert(both.trailing_zeros() as usize);
                }
            }
        }
        assert_eq!(
            f.single_overlap_nodes().into_iter().collect::<BTreeSet<_>>(),
            exp_over,
            "overlap case {case}"
        );
    }
    assert!(
        with_missing > 0 && no_quorum > 0 && disjoint > 0 && intersects > 0 && deep > 0,
        "coverage with_missing={with_missing} no_quorum={no_quorum} disjoint={disjoint} intersects={intersects} deep={deep}"
    );
    println!(
        "800 systems: with_missing={with_missing} no_quorum={no_quorum} disjoint={disjoint} intersects={intersects} deep-nested systems={deep}"
    );
}
