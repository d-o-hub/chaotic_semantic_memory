//! Namespace deletion counts and listing errors — issue #1151.
//!
//! `delete_namespace` used to return the *in-memory* concept count, so deleting a
//! namespace that existed only on disk returned `Ok(0)` while removing real rows.
//! `list_namespaces` swallowed a storage error and returned an incomplete
//! memory-only list, which reads exactly like a healthy answer.
//!
//! These live in `src/` (not `tests/`) so the `--lib` mutation profile compiles
//! and runs them; `src/framework_namespaces.rs` is at the 500-LOC gate, hence the
//! separate module.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crate::framework::ChaoticSemanticFramework;
use csm_core_lib::hyperdim::HVec10240;
use tempfile::tempdir;

async fn build(
    db_path: &std::path::Path,
    ns: &str,
) -> csm_core_lib::error::Result<ChaoticSemanticFramework> {
    ChaoticSemanticFramework::builder()
        .with_local_db(db_path.to_str().expect("utf-8 temp path"))
        .with_namespace(ns)
        .build()
        .await
}

/// Seed `namespace` with two concepts and one association, then close the handle.
async fn seed_two_concepts(db_path: &std::path::Path, namespace: &str) {
    let fw = build(db_path, namespace).await.expect("seed build");
    fw.inject_concept("b1", HVec10240::random())
        .await
        .expect("inject b1");
    fw.inject_concept("b2", HVec10240::random())
        .await
        .expect("inject b2");
    fw.associate("b1", "b2", 0.5_f32).await.expect("associate");
}

#[tokio::test]
async fn delete_namespace_reports_the_durable_count_when_it_is_not_in_memory() {
    // The measured defect: a namespace that exists only on disk was deleted and
    // reported as 0 concepts, because the count came from memory.
    let dir = tempdir().expect("tempdir");
    let db = dir.path().join("durable.db");
    seed_two_concepts(&db, "B").await;

    let fw = build(&db, "A").await.expect("reopen on A");
    let deleted = fw.delete_namespace("B").await.expect("delete B");
    assert_eq!(
        deleted, 2,
        "deleting a disk-only namespace must report the rows it removed"
    );

    let again = fw.delete_namespace("B").await.expect("delete B twice");
    assert_eq!(again, 0, "a second delete removes nothing");

    // The removal is durable and namespace A is untouched.
    drop(fw);
    let reopened = build(&db, "A").await.expect("reopen after delete");
    let names = reopened.list_namespaces().await.expect("list");
    assert!(
        !names.iter().any(|ns| ns == "B"),
        "deleted namespace must stay deleted, got {names:?}"
    );
    assert!(
        names.iter().any(|ns| ns == "A"),
        "the surviving namespace must still be listed, got {names:?}"
    );
}

#[tokio::test]
async fn delete_namespace_keeps_the_other_namespace_intact() {
    let dir = tempdir().expect("tempdir");
    let db = dir.path().join("isolated.db");
    seed_two_concepts(&db, "B").await;
    let fw_a = build(&db, "A").await.expect("reopen on A");
    fw_a.inject_concept("a1", HVec10240::random())
        .await
        .expect("inject a1");

    assert_eq!(fw_a.delete_namespace("B").await.expect("delete B"), 2);

    assert!(
        fw_a.get_concept("a1").await.expect("get a1").is_some(),
        "A's record must survive B's deletion"
    );
    let fw_b = build(&db, "B").await.expect("reopen on B");
    assert!(
        fw_b.get_concept("b1").await.expect("get b1").is_none(),
        "B's records must be gone"
    );
}

#[tokio::test]
async fn delete_namespace_uses_the_memory_count_without_persistence() {
    let fw = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .expect("memory-only build");
    fw.inject_concept("m1", HVec10240::random())
        .await
        .expect("inject m1");
    fw.inject_concept("m2", HVec10240::random())
        .await
        .expect("inject m2");

    assert_eq!(
        fw.delete_namespace("_default").await.expect("delete"),
        2,
        "without persistence the in-memory count is the only count"
    );
    assert_eq!(fw.delete_namespace("_default").await.expect("delete"), 0);
}

#[tokio::test]
async fn delete_namespace_counts_a_capacity_limited_namespace() {
    // A capped framework holds fewer concepts than it persisted, so the durable
    // count must not be derived from the in-memory map (3 rows, 1 resident).
    let dir = tempdir().expect("tempdir");
    let db = dir.path().join("capped.db");
    let seed = ChaoticSemanticFramework::builder()
        .with_local_db(db.to_str().expect("utf-8 temp path"))
        .with_max_concepts(1)
        .build()
        .await
        .expect("capped build");
    for id in ["c1", "c2", "c3"] {
        seed.inject_concept(id, HVec10240::random())
            .await
            .expect("inject");
    }
    assert_eq!(
        seed.stats().await.expect("stats").concept_count,
        1,
        "the cap must have evicted down to one resident concept"
    );

    // The same capped handle: one resident concept, three durable rows. A count
    // taken from memory answers 1; the rows actually removed are 3.
    assert_eq!(
        seed.delete_namespace("_default").await.expect("delete"),
        3,
        "the durable count is the number of rows removed, not the resident count"
    );
}

#[tokio::test]
async fn delete_namespace_failure_leaves_memory_intact() {
    let dir = tempdir().expect("tempdir");
    let db = dir.path().join("rollback.db");
    let fw = build(&db, "A").await.expect("build");
    fw.inject_concept("keep", HVec10240::random())
        .await
        .expect("inject");

    fw.persistence
        .as_ref()
        .expect("persistence is enabled")
        .set_simulate_failure(true);

    assert!(
        fw.delete_namespace("A").await.is_err(),
        "a storage failure must surface"
    );
    fw.persistence
        .as_ref()
        .expect("persistence is enabled")
        .set_simulate_failure(false);

    assert!(
        fw.get_concept("keep").await.expect("get").is_some(),
        "a refused delete must not clear the in-memory namespace"
    );
}

#[tokio::test]
async fn list_namespaces_propagates_a_storage_error() {
    // The defect: a failing storage query was swallowed (`if let Ok(persisted)`),
    // so the caller saw a complete-looking list that was only the memory keys.
    let dir = tempdir().expect("tempdir");
    let db = dir.path().join("listing.db");
    let fw = build(&db, "A").await.expect("build");
    fw.inject_concept("x", HVec10240::random())
        .await
        .expect("inject");

    fw.persistence
        .as_ref()
        .expect("persistence is enabled")
        .set_simulate_failure(true);

    let result = fw.list_namespaces().await;
    assert!(
        result.is_err(),
        "a failed storage query must surface, not degrade to the memory list: {result:?}"
    );
}

#[tokio::test]
async fn list_namespaces_merges_memory_and_disk_deterministically() {
    let dir = tempdir().expect("tempdir");
    let db = dir.path().join("merge.db");
    seed_two_concepts(&db, "disk_only").await;

    let fw = build(&db, "memory_only").await.expect("reopen");
    let names = fw.list_namespaces().await.expect("list");
    assert_eq!(
        names,
        vec!["disk_only".to_string(), "memory_only".to_string()],
        "memory and disk names must be deduplicated and ordered"
    );
    // Idempotent: ordering is a property of the merge, not of one call.
    assert_eq!(fw.list_namespaces().await.expect("list twice"), names);
}
