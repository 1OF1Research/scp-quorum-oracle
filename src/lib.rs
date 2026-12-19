//! Exhaustive reference oracle for small Stellar Consensus Protocol
//! federated Byzantine agreement systems.
//!
//! A quorum set is a threshold over validators and nested inner sets, the
//! concise k-of-n form SCP uses. A quorum is a non-empty node set that
//! satisfies the quorum set of each of its members. Quorum intersection
//! holds when each pair of quorums shares a node.
//!
//! This is a differential-testing oracle, never a production checker:
//! it walks each subset, so it refuses systems past [`MAX_NODES`].
//! stellar-core shipped its own checker for live networks; a slow,
//! plain oracle is useful precisely because it shares no pruning logic
//! with a pruned path, so a disagreement on a small system is a real
//! finding for one side or the other.
//!
//! Bounds named plainly: node identity is an index, so no StrKey or XDR
//! parsing lives here; self-inclusion is the caller's modelling choice
//! and is not forced; duplicate validators inside one level are refused
//! because a threshold over a multiset would count one node twice.

pub const MAX_NODES: usize = 20;
pub const MAX_DEPTH: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuorumSet {
    pub threshold: u32,
    pub validators: Vec<usize>,
    pub inner: Vec<QuorumSet>,
}

impl QuorumSet {
    pub fn flat(threshold: u32, validators: Vec<usize>) -> Self {
        Self { threshold, validators, inner: Vec::new() }
    }
    fn validate(&self, n: usize, depth: usize) -> Result<(), String> {
        if depth > MAX_DEPTH {
            return Err(format!("nesting past {MAX_DEPTH} levels"));
        }
        let members = self.validators.len() + self.inner.len();
        if members == 0 {
            return Err("empty quorum set".into());
        }
        if self.threshold == 0 || self.threshold as usize > members {
            return Err(format!("threshold {} outside 1..={members}", self.threshold));
        }
        let mut seen = Vec::new();
        for &v in &self.validators {
            if v >= n {
                return Err(format!("validator {v} outside 0..{n}"));
            }
            if seen.contains(&v) {
                return Err(format!("validator {v} repeated in one level"));
            }
            seen.push(v);
        }
        for s in &self.inner {
            s.validate(n, depth + 1)?;
        }
        Ok(())
    }
    /// Does node mask `set` satisfy this threshold predicate?
    fn satisfied_by(&self, set: u32) -> bool {
        let mut count = 0u32;
        for &v in &self.validators {
            if v < 32 && set >> v & 1 == 1 {
                count += 1;
            }
        }
        for s in &self.inner {
            if s.satisfied_by(set) {
                count += 1;
            }
        }
        count >= self.threshold
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status { Intersects, Disjoint(u32,u32), NoQuorum }

#[derive(Debug, Clone)]
pub struct Fbas {
    /// One quorum set per node, indexed by node. A missing (null) set is
    /// kept as a placeholder and named in `missing`; such a node has no
    /// slices, so no quorum can contain it. This mirrors the distinct
    /// no-quorum status current stellar-core reporting separates from
    /// intersection (a halted system must never read as intersecting).
    sets: Vec<QuorumSet>,
    missing: u32,
}

impl Fbas {
    /// Validated quorum sets, read-only: fields stay private so no caller
    /// can build or mutate an unvalidated system (threshold 0, a validator
    /// repeated in one level, nesting past the bound, or past 20 nodes).
    pub fn sets(&self) -> &[QuorumSet] { &self.sets }
    pub fn missing(&self) -> u32 { self.missing }
    pub fn new(sets: Vec<QuorumSet>) -> Result<Self, String> {
        if sets.is_empty() {
            return Err("no nodes".into());
        }
        if sets.len() > MAX_NODES {
            return Err(format!("{} nodes past exhaustive bound {MAX_NODES}", sets.len()));
        }
        for (i, s) in sets.iter().enumerate() {
            s.validate(sets.len(), 1).map_err(|e| format!("node {i}: {e}"))?;
        }
        Ok(Self { sets, missing: 0 })
    }
    pub fn with_missing(sets: Vec<Option<QuorumSet>>) -> Result<Self,String> {
        if sets.is_empty() { return Err("no nodes".into()); }
        if sets.len() > MAX_NODES { return Err(format!("{} nodes past exhaustive bound {MAX_NODES}", sets.len())); }
        let n=sets.len(); let mut missing=0u32; let mut out=Vec::new();
        for (i,s) in sets.into_iter().enumerate() {
            match s { Some(q)=>{ q.validate(n,1).map_err(|e|format!("node {i}: {e}"))?; out.push(q); }
                      None=>{ missing|=1<<i; out.push(QuorumSet::flat(1,vec![i])); } }
        }
        Ok(Self{sets:out,missing})
    }
    pub fn status(&self) -> Status {
        if self.quorums().is_empty() { Status::NoQuorum }
        else if let Some((a,b))=self.disjoint_pair() { Status::Disjoint(a,b) }
        else { Status::Intersects }
    }
    /// Report a validator repeated anywhere in one quorum-set tree
    /// ({{A,B},{A,C}}): a general FBAS oracle may model overlap on
    /// purpose, and whether a given stellar-core configuration path
    /// accepts such a tree was not verified in this package, so the
    /// two readings are never silently conflated.
    /// Returns (node whose set, repeated validator).
    pub fn core_duplicate_entries(&self) -> Vec<(usize,usize)> {
        fn walk(q:&QuorumSet, seen:&mut Vec<usize>, dup:&mut Vec<usize>) {
            for &v in &q.validators { if seen.contains(&v) { if !dup.contains(&v){dup.push(v);} } else { seen.push(v); } }
            for i in &q.inner { walk(i,seen,dup); }
        }
        let mut out=Vec::new();
        for (i,q) in self.sets.iter().enumerate() {
            if self.missing>>i&1==1 { continue; }
            let (mut seen,mut dup)=(Vec::new(),Vec::new()); walk(q,&mut seen,&mut dup);
            dup.sort_unstable(); out.extend(dup.into_iter().map(|v|(i,v)));
        }
        out
    }
    pub fn is_quorum(&self, set: u32) -> bool {
        if self.sets.is_empty() || self.sets.len() > MAX_NODES
            || set == 0 || set >> self.sets.len() != 0 || set & self.missing != 0 {
            return false;
        }
        (0..self.sets.len())
            .filter(|&i| set >> i & 1 == 1)
            .all(|i| self.sets[i].satisfied_by(set))
    }
    pub fn quorums(&self) -> Vec<u32> {
        if self.sets.is_empty() || self.sets.len() > MAX_NODES { return Vec::new(); }
        (1..(1u32 << self.sets.len())).filter(|&s| self.is_quorum(s)).collect()
    }
    /// For each mask, one quorum contained in it, or 0 (subset DP over
    /// 2^n masks). This keeps minimal/disjoint reads at the subset-walk
    /// scale instead of comparing every quorum pair, which at 20 nodes
    /// with many quorums ran past an 8-second bound in release mode.
    fn quorum_subsets(&self, quorums: &[u32]) -> Vec<u32> {
        let n = self.sets.len();
        let mut sub = vec![0u32; 1usize << n];
        for &q in quorums { sub[q as usize] = q; }
        for i in 0..n {
            for m in 0..sub.len() {
                if m >> i & 1 == 1 && sub[m] == 0 { sub[m] = sub[m ^ (1 << i)]; }
            }
        }
        sub
    }
    /// Quorums with no proper subset that is also a quorum.
    pub fn minimal_quorums(&self) -> Vec<u32> {
        let all = self.quorums();
        if all.is_empty() { return Vec::new(); }
        let sub = self.quorum_subsets(&all);
        all.into_iter().filter(|&q| {
            // A proper quorum subset would sit inside q minus some node.
            !(0..self.sets.len()).any(|i| q >> i & 1 == 1 && sub[(q ^ (1 << i)) as usize] != 0)
        }).collect()
    }
    /// A disjoint quorum pair, if one exists: the first minimal quorum
    /// (by mask) that has a disjoint partner, with a partner read from
    /// the subset DP, which may itself be non-minimal. Checking minimal
    /// quorums is enough: a disjoint pair contains a disjoint minimal pair.
    pub fn disjoint_pair(&self) -> Option<(u32, u32)> {
        let all = self.quorums();
        if all.is_empty() { return None; }
        let sub = self.quorum_subsets(&all);
        let full = (1u32 << self.sets.len()) - 1;
        let mins: Vec<u32> = all.into_iter().filter(|&q| {
            !(0..self.sets.len()).any(|i| q >> i & 1 == 1 && sub[(q ^ (1 << i)) as usize] != 0)
        }).collect();
        for a in mins {
            let b = sub[(full & !a) as usize];
            if b != 0 { return Some((a, b)); }
        }
        None
    }
    pub fn has_quorum_intersection(&self) -> bool {
        !self.quorums().is_empty() && self.disjoint_pair().is_none()
    }
    /// Nodes whose removal (from the node list and from each slice,
    /// thresholds unchanged) leaves no quorum at all. A liveness read,
    /// distinct from intersection: a system can intersect and still
    /// depend on one node to form a quorum.
    pub fn liveness_critical(&self) -> Vec<usize> {
        if self.quorums().is_empty() {
            return Vec::new(); // reachable with missing sets: halted, not critical
        }
        (0..self.sets.len())
            .filter(|&gone| {
                !(1..(1u32 << self.sets.len()))
                    .any(|s| s >> gone & 1 == 0 && self.is_quorum(s))
            })
            .collect()
    }
    /// Pair scan over minimal quorums, so this one read can still run
    /// long near MAX_NODES when minimal quorums are numerous.
    /// Minimal-quorum pairs whose whole overlap is one node: the overlap
    /// node behaving inconsistently has the same effect as disjoint
    /// quorums, per the SCP paper. Returns the distinct overlap nodes.
    pub fn single_overlap_nodes(&self) -> Vec<usize> {
        let mins = self.minimal_quorums();
        let mut out = Vec::new();
        for (i, &a) in mins.iter().enumerate() {
            for &b in &mins[i + 1..] {
                let both = a & b;
                if both.count_ones() == 1 {
                    let node = both.trailing_zeros() as usize;
                    if !out.contains(&node) {
                        out.push(node);
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }
}

/// Node-index mask. Panics on an index at or past 32 rather than
/// aliasing it onto a low node in release mode.
pub fn mask(nodes: &[usize]) -> u32 {
    nodes.iter().fold(0, |m, &n| { assert!(n < 32, "node index {n} past mask width"); m | 1 << n })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uniform(n: usize, k: u32) -> Fbas {
        Fbas::new((0..n).map(|_| QuorumSet::flat(k, (0..n).collect())).collect()).unwrap()
    }

    #[test]
    fn three_of_four_intersects() {
        let f = uniform(4, 3);
        assert!(f.has_quorum_intersection());
        assert_eq!(f.minimal_quorums().len(), 4);
        assert!(f.liveness_critical().is_empty());
    }

    #[test]
    fn two_of_four_splits() {
        // Threshold one step lower and {0,1} / {2,3} are both quorums.
        let f = uniform(4, 2);
        let (a, b) = f.disjoint_pair().expect("disjoint pair");
        assert_eq!(a & b, 0);
        assert!(!f.has_quorum_intersection());
    }

    #[test]
    fn paper_disjoint_groups() {
        // SCP paper shape: two groups trusting only themselves.
        let mut sets = Vec::new();
        for _ in 0..3 { sets.push(QuorumSet::flat(3, vec![0, 1, 2])); }
        for _ in 0..3 { sets.push(QuorumSet::flat(3, vec![3, 4, 5])); }
        let f = Fbas::new(sets).unwrap();
        assert_eq!(f.disjoint_pair(), Some((mask(&[0, 1, 2]), mask(&[3, 4, 5]))));
        // The whole set is a quorum too, and that rescues nothing.
        assert!(f.is_quorum(mask(&[0, 1, 2, 3, 4, 5])));
    }

    #[test]
    fn nested_organisations() {
        // Three organisations of two; each node wants 2 of 3 orgs,
        // an org counts when both its nodes are present.
        let org = |a: usize, b: usize| QuorumSet::flat(2, vec![a, b]);
        let set = QuorumSet { threshold: 2, validators: vec![],
            inner: vec![org(0, 1), org(2, 3), org(4, 5)] };
        let f = Fbas::new(vec![set; 6]).unwrap();
        assert!(f.is_quorum(mask(&[0, 1, 2, 3])));
        assert!(!f.is_quorum(mask(&[0, 2, 4]))); // one per org: no org counts
        assert!(f.has_quorum_intersection());
    }

    #[test]
    fn single_overlap_node_named() {
        // Left quorum {0,1,2}, right {2,3,4}: node 2 carries safety alone.
        let left = QuorumSet::flat(3, vec![0, 1, 2]);
        let right = QuorumSet::flat(3, vec![2, 3, 4]);
        let bridge = QuorumSet { threshold: 1, validators: vec![],
            inner: vec![left.clone(), right.clone()] };
        let f = Fbas::new(vec![left.clone(), left, bridge, right.clone(), right]).unwrap();
        assert!(f.has_quorum_intersection());
        assert!(f.single_overlap_nodes().contains(&2));
        assert_eq!(f.liveness_critical(), vec![2]);
    }

    #[test]
    fn validation_refuses_bad_shapes() {
        assert!(Fbas::new(vec![QuorumSet::flat(0, vec![0])]).is_err());
        assert!(Fbas::new(vec![QuorumSet::flat(2, vec![0])]).is_err());
        assert!(Fbas::new(vec![QuorumSet::flat(1, vec![0, 0])]).is_err());
        assert!(Fbas::new(vec![QuorumSet::flat(1, vec![7])]).is_err());
        assert!(Fbas::new(vec![QuorumSet::flat(1, vec![])]).is_err());
        assert!(Fbas::new(vec![]).is_err());
    }

    #[test]
    fn exhaustive_bound_refused_not_slow() {
        let sets: Vec<_> = (0..21).map(|i| QuorumSet::flat(1, vec![i])).collect();
        assert!(Fbas::new(sets).unwrap_err().contains("exhaustive bound"));
    }

    #[test]
    fn depth_bound() {
        let mut s = QuorumSet::flat(1, vec![0]);
        for _ in 0..4 {
            s = QuorumSet { threshold: 1, validators: vec![], inner: vec![s] };
        }
        assert!(Fbas::new(vec![s]).is_err());
    }

    #[test]
    fn empty_and_out_of_range_masks_are_not_quorums() {
        let f = uniform(3, 2);
        assert!(!f.is_quorum(0));
        assert!(!f.is_quorum(mask(&[0, 1, 9])));
    }

    #[test]
    fn minimal_quorums_have_no_quorum_subset() {
        let f = uniform(7, 5);
        for q in f.minimal_quorums() {
            assert_eq!(q.count_ones(), 5);
        }
        assert!(f.has_quorum_intersection());
    }

    #[test]
    fn missing_qset_can_mean_no_quorum_not_intersection() {
        // Each present node needs the missing node 2: halted, not safe.
        let f=Fbas::with_missing(vec![Some(QuorumSet::flat(2,vec![0,2])),
            Some(QuorumSet::flat(2,vec![1,2])), None]).unwrap();
        assert_eq!(f.status(), Status::NoQuorum);
        assert!(!f.has_quorum_intersection());
        // A missing bystander does not stop a quorum that never needed it.
        let g=Fbas::with_missing(vec![Some(QuorumSet::flat(2,vec![0,1])),
            Some(QuorumSet::flat(2,vec![0,1])), None]).unwrap();
        assert_eq!(g.status(), Status::Intersects);
    }
    #[test]
    fn core_duplicate_across_inner_sets_named() {
        let q=QuorumSet{threshold:1,validators:vec![],inner:vec![
            QuorumSet::flat(2,vec![0,1]),QuorumSet::flat(2,vec![0,2])]};
        let f=Fbas::new(vec![q,QuorumSet::flat(1,vec![1]),QuorumSet::flat(1,vec![2])]).unwrap();
        assert_eq!(f.core_duplicate_entries(), vec![(0,0)]);
        assert!(uniform(4,3).core_duplicate_entries().is_empty());
    }
    #[test]
    fn status_three_way() {
        assert_eq!(uniform(4,3).status(), Status::Intersects);
        assert!(matches!(uniform(4,2).status(), Status::Disjoint(_,_)));
    }
}
