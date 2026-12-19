//! New ground past the recorded 600-system differential (Fbas::new only,
//! quorums/minimal/disjoint/intersection): missing sets and the three-way
//! status, liveness-critical, single-overlap, and core duplicate entries,
//! against a set-based reference. Still NOT stellar-core; that run is owed.
use scp_quorum_oracle::*;
use std::collections::BTreeSet;
fn sat(q:&QuorumSet,s:&BTreeSet<usize>)->bool{
 q.validators.iter().filter(|v|s.contains(v)).count()
 +q.inner.iter().filter(|i|sat(i,s)).count()>=q.threshold as usize}
fn ref_quorums(f:&Fbas)->BTreeSet<BTreeSet<usize>>{
 let n=f.sets().len();let mut out=BTreeSet::new();
 for m in 1..(1u32<<n){let s:BTreeSet<usize>=(0..n).filter(|i|m>>i&1==1).collect();
  if s.iter().all(|&i|f.missing()>>i&1==0&&sat(&f.sets()[i],&s)){out.insert(s);}}out}
fn leaves(q:&QuorumSet,out:&mut Vec<usize>){out.extend(&q.validators);for i in &q.inner{leaves(i,out)}}
struct Rng(u64);impl Rng{fn n(&mut self,m:u64)->u64{self.0=self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);(self.0>>33)%m}}
#[test]
fn missing_status_critical_overlap_duplicates(){
 let mut r=Rng(0x2026_1214_2027);let(mut noq,mut inter,mut disj,mut crit,mut over,mut dup,mut miss)=(0,0,0,0,0,0,0);
 for case in 0..800{
  let n=2+r.n(6) as usize;
  let sets:Vec<Option<QuorumSet>>=(0..n).map(|i|{
   if r.n(5)==0{return None;}
   if case%2==0&&n>=4{ // overlapping inner sets: validator 0 in both
     let a=QuorumSet::flat(1+r.n(2) as u32,vec![0,1]);
     let b=QuorumSet::flat(1+r.n(2) as u32,vec![0,n-1]);
     Some(QuorumSet{threshold:1+r.n(2) as u32,validators:vec![],inner:vec![a,b]})
   }else{let mut vs:Vec<usize>=(0..n).filter(|_|r.n(2)==0).collect();
     if vs.is_empty(){vs.push(i);}
     Some(QuorumSet::flat(1+r.n(vs.len() as u64) as u32,vs))}}).collect();
  if sets.iter().any(|s|s.is_none()){miss+=1;}
  let f=Fbas::with_missing(sets).unwrap();
  let qs=ref_quorums(&f);
  let mins:Vec<&BTreeSet<usize>>=qs.iter().filter(|q|!qs.iter().any(|o|o!=*q&&o.is_subset(q))).collect();
  let exp_disj=mins.iter().any(|a|mins.iter().any(|b|a.is_disjoint(b)));
  match f.status(){
    Status::NoQuorum=>{assert!(qs.is_empty(),"case {case}");noq+=1;}
    Status::Intersects=>{assert!(!qs.is_empty()&&!exp_disj,"case {case}");inter+=1;}
    Status::Disjoint(a,b)=>{assert!(exp_disj&&a&b==0&&f.is_quorum(a)&&f.is_quorum(b),"case {case}");disj+=1;}}
  let exp_crit:Vec<usize>=if qs.is_empty(){vec![]}else{(0..n).filter(|g|qs.iter().all(|q|q.contains(g))).collect()};
  assert_eq!(f.liveness_critical(),exp_crit,"critical {case}");if !exp_crit.is_empty(){crit+=1;}
  let mut exp_over=BTreeSet::new();
  for a in &mins{for b in &mins{let both:Vec<usize>=a.intersection(b).copied().collect();
    if a!=b&&both.len()==1{exp_over.insert(both[0]);}}}
  assert_eq!(f.single_overlap_nodes(),exp_over.into_iter().collect::<Vec<_>>(),"overlap {case}");
  if !f.single_overlap_nodes().is_empty(){over+=1;}
  let mut exp_dup=Vec::new();
  for(i,q) in f.sets().iter().enumerate(){if f.missing()>>i&1==1{continue;}
    let mut all=Vec::new();leaves(q,&mut all);
    let d:BTreeSet<usize>=all.iter().copied().filter(|v|all.iter().filter(|x|x==&v).count()>1).collect();
    exp_dup.extend(d.into_iter().map(|v|(i,v)));}
  assert_eq!(f.core_duplicate_entries(),exp_dup,"dup {case}");if !exp_dup.is_empty(){dup+=1;}
  // no quorum ever contains a missing node
  assert!(f.quorums().iter().all(|q|q&f.missing()==0));
 }
 println!("800 systems: missing={miss} no-quorum={noq} intersecting={inter} disjoint={disj} critical-nonempty={crit} overlap-nonempty={over} dup-nonempty={dup}");
 assert!(miss>0&&noq>0&&inter>0&&disj>0&&crit>0&&over>0&&dup>0);
}
#[test]
fn all_missing_is_no_quorum(){
 let f=Fbas::with_missing(vec![None,None,None]).unwrap();
 assert_eq!(f.status(),Status::NoQuorum);
 assert!(f.liveness_critical().is_empty()&&f.single_overlap_nodes().is_empty());
 assert!(f.core_duplicate_entries().is_empty());
}
