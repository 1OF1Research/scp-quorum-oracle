//! Differential check: the bit-mask oracle against an independently written
//! set-based reading of the same definitions, over deterministic planted
//! small systems. This is NOT stellar-core's fast checker (not present on
//! this machine, checked 2026-12-14); that run stays owed. It catches
//! mask/representation faults, not a shared misreading of SCP.
use scp_quorum_oracle::*;
use std::collections::BTreeSet;
fn sat(q:&QuorumSet,s:&BTreeSet<usize>)->bool{
 let c=q.validators.iter().filter(|v|s.contains(v)).count()
      +q.inner.iter().filter(|i|sat(i,s)).count();
 c>=q.threshold as usize}
fn quorums_ref(f:&Fbas)->BTreeSet<u32>{
 let n=f.sets().len(); let mut out=BTreeSet::new();
 for m in 1..(1u32<<n){ let s:BTreeSet<usize>=(0..n).filter(|i|m>>i&1==1).collect();
  if m&f.missing()==0 && s.iter().all(|&i|sat(&f.sets()[i],&s)){out.insert(m);} } out}
struct Rng(u64); impl Rng{fn n(&mut self,m:u64)->u64{self.0=self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);(self.0>>33)%m}}
#[test]
fn differential_planted_small_systems(){
 let mut r=Rng(0x5eed_2026_1214); let (mut inter,mut disj,mut nested)=(0,0,0);
 for case in 0..600{
  let n=2+r.n(6) as usize; // 2..=7 nodes
  let sets:Vec<QuorumSet>=(0..n).map(|_|{
   if case%3==0 && n>=4 { nested+=1;
     let a=QuorumSet::flat(1+r.n(2) as u32,vec![0,1]);
     let b=QuorumSet::flat(1+r.n((n-2) as u64) as u32,(2..n).collect());
     QuorumSet{threshold:1+r.n(2) as u32,validators:vec![],inner:vec![a,b]}
   } else {
     let mut vs:Vec<usize>=(0..n).filter(|_|r.n(2)==0).collect();
     if vs.is_empty(){vs.push(r.n(n as u64) as usize);}
     QuorumSet::flat(1+r.n(vs.len() as u64) as u32,vs)}}).collect();
  let f=Fbas::new(sets).unwrap();
  let expect=quorums_ref(&f);
  assert_eq!(f.quorums().into_iter().collect::<BTreeSet<_>>(),expect,"case {case}");
  let exp_min:BTreeSet<u32>=expect.iter().copied().filter(|q|!expect.iter().any(|o|o!=q&&o&q==*o)).collect();
  assert_eq!(f.minimal_quorums().into_iter().collect::<BTreeSet<_>>(),exp_min,"mins {case}");
  let exp_disj=expect.iter().any(|a|expect.iter().any(|b|a&b==0));
  assert_eq!(f.disjoint_pair().is_some(),exp_disj,"disjoint {case}");
  assert_eq!(f.has_quorum_intersection(),!expect.is_empty()&&!exp_disj,"inter {case}");
  if exp_disj{disj+=1}else if !expect.is_empty(){inter+=1}
 }
 assert!(inter>0&&disj>0&&nested>0,"coverage inter={inter} disj={disj} nested-sets={nested}");
 println!("600 systems: intersecting={inter} disjoint={disj} nested-sets={nested}");
}
