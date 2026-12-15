//! Unit tests for `persistence_clear.rs` (#1151).
//!
//! The `--lib` mutation profile runs each selected package's own lib target, so
//! the root crate's `framework_namespace_delete_tests` never reaches a mutant in
//! `crates/csm-persistence`. Every clearing operation therefore asserts its
//! effect here, in the crate that owns it: a mutant that returns a constant
//! count, or that turns a clear into a no-op, fails one of these.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crate::persistence::Persistence;
use csm_core_lib::hyperdim::HVec10240;
use csm_memory::Concept;
use std::collections::HashMap;
use tempfile::NamedTempFile;

fn make_concept(id: &str) -> Concept {
    Concept {
        id: id.to_string(),
        vector: HVec10240::random(),
        metadata: HashMap::new(),
        created_at: 0,
        modified_at: 0,
        expires_at: None,
        canonical_concept_ids: Vec::new(),
    }
}

async fn open() -> (Persistence, NamedTempFile) {
    let temp = NamedTempFile::new().expect("Failed to create temp file");
    let path = temp.path().to_str().expect("Invalid path");
    let persistence = Persistence::new_local(path)
        .await
        .expect("Failed to create persistence");
    (persistence, temp)
}

/// Namespace `B` gets two concepts and one association; `A` gets one concept.
async fn seed(persistence: &Persistence) {
    for id in ["b1", "b2"] {
        persistence
            .save_concept("B", &make_concept(id))
            .await
            .expect("save B concept");
    }
    persistence
        .save_concept("A", &make_concept("a1"))
        .await
        .expect("save A concept");
    persistence
        .save_association("B", "b1", "b2", 0.5)
        .await
        .expect("save association");
}

async fn concept_count(persistence: &Persistence, ns: &str) -> usize {
    persistence
        .load_all_concepts::<HVec10240>(ns)
        .await
        .expect("load concepts")
        .len()
}

#[tokio::test]
async fn clear_namespace_counted_reports_the_rows_it_removed() {
    let (persistence, _temp) = open().await;
    seed(&persistence).await;
    let revision_before = persistence
        .get_namespace_revision("B")
        .await
        .expect("revision before");

    let removed = persistence
        .clear_namespace_counted("B")
        .await
        .expect("counted clear");

    // Two, not 0 or 1: the count is the concept rows the DELETE changed.
    assert_eq!(removed, 2);
    assert_eq!(concept_count(&persistence, "B").await, 0);
    assert!(
        persistence
            .load_associations("B", "b1")
            .await
            .expect("load associations")
            .is_empty(),
        "dependent association rows go with the namespace"
    );
    assert_eq!(
        concept_count(&persistence, "A").await,
        1,
        "a sibling namespace is untouched"
    );
    assert!(
        persistence
            .get_namespace_revision("B")
            .await
            .expect("revision after")
            > revision_before,
        "the clear bumps the namespace revision in the same transaction"
    );
}

#[tokio::test]
async fn clear_namespace_counted_answers_zero_when_the_rows_are_already_gone() {
    let (persistence, _temp) = open().await;
    seed(&persistence).await;

    assert_eq!(
        persistence
            .clear_namespace_counted("B")
            .await
            .expect("first clear"),
        2
    );
    assert_eq!(
        persistence
            .clear_namespace_counted("B")
            .await
            .expect("second clear"),
        0,
        "the count is the statement's own report, so a repeat removes nothing"
    );
    assert_eq!(
        persistence
            .clear_namespace_counted("never-written")
            .await
            .expect("clear unknown namespace"),
        0
    );
}

#[tokio::test]
async fn clear_namespace_removes_the_rows_and_spares_other_namespaces() {
    let (persistence, _temp) = open().await;
    seed(&persistence).await;

    persistence.clear_namespace("B").await.expect("clear B");

    assert_eq!(concept_count(&persistence, "B").await, 0);
    assert!(
        persistence
            .load_associations("B", "b1")
            .await
            .expect("load associations")
            .is_empty()
    );
    assert_eq!(concept_count(&persistence, "A").await, 1);
}

#[tokio::test]
async fn clear_all_removes_every_namespace() {
    let (persistence, _temp) = open().await;
    seed(&persistence).await;

    persistence.clear_all().await.expect("clear all");

    assert_eq!(concept_count(&persistence, "A").await, 0);
    assert_eq!(concept_count(&persistence, "B").await, 0);
    assert!(
        persistence
            .load_associations("B", "b1")
            .await
            .expect("load associations")
            .is_empty()
    );
}
