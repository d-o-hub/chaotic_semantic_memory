#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use crate::singularity::{Concept, Singularity};
use crate::singularity_types::SingularityConfig;
use csm_core_lib::hyperdim::HVec10240;

fn concept_at(id: &str, created_at: u64) -> Concept {
    Concept {
        id: id.to_string(),
        vector: HVec10240::zero(),
        created_at,
        modified_at: created_at,
        ..Default::default()
    }
}

fn capped(limit: usize) -> Singularity<HVec10240> {
    Singularity::new(SingularityConfig {
        max_concepts: Some(limit),
        ..SingularityConfig::default()
    })
}

fn ids(sing: &Singularity<HVec10240>, ns: &str) -> Vec<String> {
    let mut ids: Vec<String> = sing
        .get_namespace(ns)
        .map(|state| state.concepts.keys().cloned().collect())
        .unwrap_or_default();
    ids.sort();
    ids
}

#[test]
fn a_tied_eviction_removes_the_smallest_resident_id() {
    for (order, expected) in [
        (["beta", "gamma"], vec!["alpha", "gamma"]),
        (["gamma", "beta"], vec!["alpha", "gamma"]),
    ] {
        let mut sing = capped(2);
        for id in order {
            sing.inject("ties", concept_at(id, 42)).unwrap();
        }
        sing.inject("ties", concept_at("alpha", 42)).unwrap();
        assert_eq!(
            ids(&sing, "ties"),
            expected,
            "with equal timestamps the smaller resident id is the one evicted, for {order:?}"
        );
    }
}

#[test]
fn recency_selection_retains_the_newest_concepts() {
    let mut sing = capped(2);
    for (id, created_at) in [("newest", 30), ("oldest", 10), ("middle", 20)] {
        sing.inject("recency", concept_at(id, created_at)).unwrap();
    }
    assert_eq!(
        ids(&sing, "recency"),
        vec!["middle".to_string(), "newest".to_string()],
        "a capped store evicts by created_at, never by arrival order"
    );
}

#[test]
fn a_capacity_of_zero_retains_only_the_concept_being_inserted() {
    let mut sing = capped(0);
    sing.inject("zero", concept_at("first", 1)).unwrap();
    assert_eq!(ids(&sing, "zero"), vec!["first".to_string()]);
    sing.inject("zero", concept_at("second", 2)).unwrap();
    assert_eq!(
        ids(&sing, "zero"),
        vec!["second".to_string()],
        "a zero cap keeps the newest insert and nothing else"
    );
}

#[test]
fn an_uncapped_store_never_evicts() {
    let mut sing = Singularity::<HVec10240>::new(SingularityConfig::default());
    for index in 0..5 {
        sing.inject("open", concept_at(&format!("c{index}"), 10))
            .unwrap();
    }
    assert_eq!(ids(&sing, "open").len(), 5);
}
