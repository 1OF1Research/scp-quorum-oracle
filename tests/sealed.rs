use scp_quorum_oracle::*;
#[test] fn constructors_are_the_only_door_and_refuse_the_plants(){
 assert!(Fbas::new(vec![QuorumSet{threshold:0,validators:vec![],inner:vec![]}]).is_err());
 assert!(Fbas::new(vec![QuorumSet::flat(2,vec![0,0])]).is_err());
 let mut s=QuorumSet::flat(1,vec![0]);
 for _ in 0..10{s=QuorumSet{threshold:1,validators:vec![],inner:vec![s]};}
 assert!(Fbas::new(vec![s]).is_err());
 assert!(Fbas::new((0..33).map(|i|QuorumSet::flat(1,vec![i])).collect()).is_err());
 let f=Fbas::with_missing(vec![Some(QuorumSet::flat(1,vec![0])),None]).unwrap();
 assert_eq!(f.sets().len(),2); assert_eq!(f.missing(),0b10);
 assert_eq!(f.core_duplicate_entries(),Vec::<(usize,usize)>::new());}
#[test] fn disjoint_partner_may_be_non_minimal_as_documented(){
 let f=Fbas::new((0..5).map(|_|QuorumSet::flat(2,(0..5).collect())).collect()).unwrap();
 let (a,b)=f.disjoint_pair().unwrap();
 assert_eq!((a,b),(0b00011,0b11100)); assert!(f.is_quorum(a)&&f.is_quorum(b)&&a&b==0);}
