//! Independent closed-form oracle: uniform k-of-n (every set = k of all n)
//! has quorums exactly the sets of size >= k. No shared subset-walk logic.
use scp_quorum_oracle::*;
fn choose(n:usize,k:usize)->usize{if k>n{0}else{(0..k).fold(1,|a,i|a*(n-i)/(i+1))}}
#[test] fn uniform_systems_match_closed_form(){
 for n in 1..=8usize{for k in 1..=n{
  let f=Fbas::new((0..n).map(|_|QuorumSet::flat(k as u32,(0..n).collect())).collect()).unwrap();
  assert_eq!(f.quorums().len(),(k..=n).map(|j|choose(n,j)).sum::<usize>(),"quorums n={n} k={k}");
  assert_eq!(f.minimal_quorums().len(),choose(n,k),"minimal n={n} k={k}");
  assert!(f.minimal_quorums().iter().all(|q|q.count_ones() as usize==k));
  assert_eq!(f.disjoint_pair().is_some(),2*k<=n,"disjoint n={n} k={k}");
  assert_eq!(f.has_quorum_intersection(),2*k>n);
  assert_eq!(f.liveness_critical(),if k==n{(0..n).collect::<Vec<_>>()}else{vec![]},"critical n={n} k={k}");
 }}
}
