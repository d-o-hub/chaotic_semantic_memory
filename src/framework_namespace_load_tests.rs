#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crate::framework::ChaoticSemanticFramework;
use crate::singularity::Concept;
use csm_core_lib::hyperdim::HVec10240;
use std::collections::HashMap;
use tempfile::tempdir;

fn seeded_concept(id: &str, created_at: u64, metadata_bytes: usize) -> Concept {
    let mut metadata = HashMap::new();
    metadata.insert(
        "blob".to_string(),
        serde_json::Value::String("x".repeat(metadata_bytes)),
    );
    Concept {
        id: id.to_string(),
        vector: HVec10240::random(),
        metadata,
        created_at,
        modified_at: created_at,
        expires_at: None,
        canonical_concept_ids: Vec::new(),
    }
}

async fn seed_rows(db: &str, ns: &str, concepts: &[Concept]) {
    let persistence = csm_persistence::Persistence::new_local(db).await.unwrap();
    for concept in concepts {
        persistence.save_concept(ns, concept).await.unwrap();
    }
    persistence.checkpoint().await.unwrap();
}

async fn resident_ids(fw: &ChaoticSemanticFramework, ns: &str) -> Vec<String> {
    let mut ids: Vec<String> = fw
        .singularity()
        .read()
        .await
        .all_concepts(ns)
        .iter()
        .map(|c| c.id.clone())
        .collect();
    ids.sort();
    ids
}

#[tokio::test]
async fn every_load_path_rejects_the_same_oversized_row() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("limits.db");
    let db = db_path.to_str().unwrap();

    seed_rows(db, "probe", &[seeded_concept("oversized", 10, 512)]).await;

    // A direct open at a generous limit accepts the row.
    let generous = ChaoticSemanticFramework::builder()
        .with_local_db(db)
        .with_namespace("probe")
        .build()
        .await
        .unwrap();
    assert_eq!(resident_ids(&generous, "probe").await, vec!["oversized"]);
    drop(generous);

    // Every path that consumes the same row at a smaller limit must reject it.
    let direct_open = ChaoticSemanticFramework::builder()
        .with_local_db(db)
        .with_namespace("probe")
        .with_max_metadata_bytes(64)
        .build()
        .await;
    assert!(
        direct_open.is_err(),
        "a direct open must reject a row over the metadata limit"
    );

    let strict = ChaoticSemanticFramework::builder()
        .with_local_db(db)
        .with_max_metadata_bytes(64)
        .build()
        .await
        .unwrap();
    assert!(
        strict.set_namespace("probe").await.is_err(),
        "a lazy load must reject the same row"
    );
    assert!(
        strict.export_namespace_to_bytes("probe").await.is_err(),
        "an export that loads lazily must reject the same row"
    );
}

#[tokio::test]
async fn a_rejected_lazy_load_stays_retryable() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("retry.db");
    let db = db_path.to_str().unwrap();

    let writer = ChaoticSemanticFramework::builder()
        .with_local_db(db)
        .build()
        .await
        .unwrap();
    writer.set_namespace("probe").await.unwrap();
    writer
        .inject_concept_with_metadata(
            "oversized",
            HVec10240::random(),
            HashMap::from([(
                "blob".to_string(),
                serde_json::Value::String("x".repeat(512)),
            )]),
        )
        .await
        .unwrap();

    let strict = ChaoticSemanticFramework::builder()
        .with_local_db(db)
        .with_max_metadata_bytes(64)
        .build()
        .await
        .unwrap();
    assert!(strict.set_namespace("probe").await.is_err());
    let sing = strict.singularity();
    let guard = sing.read().await;
    assert!(
        !guard.namespaces.contains_key("probe"),
        "a rejected load must not leave an empty namespace behind"
    );
    drop(guard);
    assert!(
        strict.export_namespace_to_bytes("probe").await.is_err(),
        "a rejected load must not answer as an empty namespace"
    );

    // Repair the row through another handle, then retry on the same one.
    writer
        .inject_concept_with_metadata(
            "oversized",
            HVec10240::random(),
            HashMap::from([("blob".to_string(), serde_json::Value::String("ok".into()))]),
        )
        .await
        .unwrap();

    strict.set_namespace("probe").await.unwrap();
    assert_eq!(resident_ids(&strict, "probe").await, vec!["oversized"]);
}

#[tokio::test]
async fn a_capped_reload_retains_the_newest_pair_for_every_row_order() {
    let permutations = [
        [("oldest", 10), ("middle", 20), ("newest", 30)],
        [("newest", 30), ("middle", 20), ("oldest", 10)],
        [("middle", 20), ("oldest", 10), ("newest", 30)],
        [("newest", 30), ("oldest", 10), ("middle", 20)],
    ];

    for (index, order) in permutations.iter().enumerate() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join(format!("cap{index}.db"));
        let db = db_path.to_str().unwrap();
        let concepts: Vec<Concept> = order
            .iter()
            .map(|(id, created_at)| seeded_concept(id, *created_at, 0))
            .collect();
        seed_rows(db, "_default", &concepts).await;

        let capped = ChaoticSemanticFramework::builder()
            .with_local_db(db)
            .with_max_concepts(2)
            .build()
            .await
            .unwrap();
        assert_eq!(
            resident_ids(&capped, "_default").await,
            vec!["middle".to_string(), "newest".to_string()],
            "row order {order:?} must not change which concepts the cap retains"
        );
    }
}

#[tokio::test]
async fn equal_timestamps_break_ties_on_the_concept_id() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("ties.db");
    let db = db_path.to_str().unwrap();
    seed_rows(
        db,
        "_default",
        &[
            seeded_concept("alpha", 42, 0),
            seeded_concept("beta", 42, 0),
            seeded_concept("gamma", 42, 0),
        ],
    )
    .await;

    let capped = ChaoticSemanticFramework::builder()
        .with_local_db(db)
        .with_max_concepts(2)
        .build()
        .await
        .unwrap();
    assert_eq!(
        resident_ids(&capped, "_default").await,
        vec!["beta".to_string(), "gamma".to_string()],
        "equal timestamps keep the ids that order last, on every reload"
    );
}

#[tokio::test]
async fn a_full_snapshot_is_not_restored_into_a_capped_namespace() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("snapshot.db");
    let db = db_path.to_str().unwrap();

    seed_rows(
        db,
        "_default",
        &[
            seeded_concept("oldest", 10, 0),
            seeded_concept("middle", 20, 0),
            seeded_concept("newest", 30, 0),
        ],
    )
    .await;

    let full = ChaoticSemanticFramework::builder()
        .with_local_db(db)
        .build()
        .await
        .unwrap();
    full.associate("oldest", "middle", 0.5).await.unwrap();
    full.persist().await.unwrap();
    assert_eq!(
        resident_ids(&full, "_default").await,
        vec![
            "middle".to_string(),
            "newest".to_string(),
            "oldest".to_string()
        ]
    );
    drop(full);

    // Reopening capped must rebuild from the retained map: the saved index
    // describes three concepts and may not be applied to a two-concept namespace.
    let capped = ChaoticSemanticFramework::builder()
        .with_local_db(db)
        .with_max_concepts(2)
        .build()
        .await
        .unwrap();
    assert_eq!(
        resident_ids(&capped, "_default").await,
        vec!["middle".to_string(), "newest".to_string()],
        "the full snapshot must be rejected, not restored"
    );
    let sing = capped.singularity();
    let guard = sing.read().await;
    let state = guard.get_namespace("_default").unwrap();
    assert!(
        state.associations.keys().all(|from| from != "oldest"),
        "an edge from a pruned concept must not survive the capped reload"
    );
    drop(guard);
    capped.persist().await.unwrap();
    drop(capped);

    // The capped checkpoint must not be mistaken for a full index either.
    let reopened_full = ChaoticSemanticFramework::builder()
        .with_local_db(db)
        .build()
        .await
        .unwrap();
    assert_eq!(
        resident_ids(&reopened_full, "_default").await,
        vec![
            "middle".to_string(),
            "newest".to_string(),
            "oldest".to_string()
        ],
        "durable rows stay authoritative, so the uncapped handle sees every id"
    );
    assert_eq!(
        reopened_full
            .get_associations("oldest")
            .await
            .unwrap()
            .len(),
        1,
        "the durable edge is restored once its endpoint is resident again"
    );
}

#[tokio::test]
async fn concurrent_persist_and_insert_complete_without_deadlock() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("coordinated.db");
    let db = db_path.to_str().unwrap();
    let fw = std::sync::Arc::new(
        ChaoticSemanticFramework::builder()
            .with_local_db(db)
            .build()
            .await
            .unwrap(),
    );

    let mut handles = Vec::new();
    for index in 0..8 {
        let fw = fw.clone();
        handles.push(tokio::spawn(async move {
            fw.inject_concept(&format!("c{index}"), HVec10240::random())
                .await
                .unwrap();
        }));
    }
    let persister = {
        let fw = fw.clone();
        tokio::spawn(async move {
            for _ in 0..8 {
                fw.persist().await.unwrap();
            }
        })
    };

    for handle in handles {
        tokio::time::timeout(std::time::Duration::from_secs(20), handle)
            .await
            .expect("insert must not deadlock against a checkpoint")
            .unwrap();
    }
    tokio::time::timeout(std::time::Duration::from_secs(20), persister)
        .await
        .expect("checkpoint must not deadlock against inserts")
        .unwrap();

    assert_eq!(resident_ids(&fw, "_default").await.len(), 8);
    fw.persist().await.unwrap();
}

#[cfg(feature = "ann-lsh")]
#[tokio::test]
async fn persist_writes_a_snapshot_a_stateful_backend_can_restore() {
    // The brute-force index is stateless and serializes to nothing, so this path
    // only exists for a stateful backend — the case the envelope was designed for.
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("envelope.db");
    let db = db_path.to_str().unwrap();

    let fw = ChaoticSemanticFramework::builder()
        .with_local_db(db)
        .with_index_backend(csm_memory::index::IndexBackend::Lsh {
            num_tables: 4,
            hash_bits: 8,
        })
        .build()
        .await
        .unwrap();
    fw.inject_concept("kept", HVec10240::random())
        .await
        .unwrap();
    fw.persist().await.unwrap();

    let persistence = fw.persistence.as_ref().unwrap();
    let envelope = persistence
        .load_index_envelope("_default", "main")
        .await
        .unwrap()
        .expect("persist must store an index envelope for the namespace it snapshotted");
    assert_eq!(
        envelope.retention_fingerprint,
        csm_memory::index_envelope::RETENTION_FULL
    );
    let revision = persistence
        .get_namespace_revision("_default")
        .await
        .unwrap();
    assert_eq!(
        envelope.namespace_revision, revision,
        "the stored snapshot must carry the revision it was taken at"
    );
}

#[tokio::test]
async fn load_merge_skips_an_edge_whose_endpoint_the_cap_pruned() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("merge_edges.db");
    let db = db_path.to_str().unwrap();
    seed_rows(
        db,
        "_default",
        &[
            seeded_concept("oldest", 10, 0),
            seeded_concept("newest", 20, 0),
        ],
    )
    .await;
    {
        let persistence = csm_persistence::Persistence::new_local(db).await.unwrap();
        persistence
            .save_association("_default", "oldest", "newest", 0.5)
            .await
            .unwrap();
        persistence.checkpoint().await.unwrap();
    }

    let fw = ChaoticSemanticFramework::builder()
        .with_local_db(db)
        .with_max_concepts(1)
        .build()
        .await
        .unwrap();
    fw.load_merge().await.unwrap();

    let sing = fw.singularity();
    let guard = sing.read().await;
    let state = guard.get_namespace("_default").unwrap();
    assert!(
        !state.associations.contains_key("oldest"),
        "a merge must not resurrect an edge whose source the cap pruned"
    );
    drop(guard);
}
