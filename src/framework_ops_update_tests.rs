//! Contract tests for `ChaoticSemanticFramework::update_concept_fields`.
//!
//! One `csm update` touching both vector and metadata is one durable mutation:
//! it records exactly one history version, and a rejected field must leave the
//! stored concept untouched instead of persisting the accepted half.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;

use csm_core_lib::error::MemoryError;
use csm_core_lib::hyperdim::HVec10240;
use serde_json::json;

use crate::framework::ChaoticSemanticFramework;

fn metadata(rev: i64) -> HashMap<String, serde_json::Value> {
    HashMap::from([("rev".to_string(), json!(rev))])
}

#[tokio::test]
async fn update_concept_fields_replaces_vector_and_metadata_together() {
    let fw = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();
    fw.inject_concept_with_metadata("both", HVec10240::random(), metadata(1))
        .await
        .unwrap();

    let next_vector = HVec10240::random();
    fw.update_concept_fields("both", Some(next_vector), Some(metadata(2)))
        .await
        .unwrap();

    let stored = fw.get_concept("both").await.unwrap().unwrap();
    assert_eq!(stored.vector, next_vector);
    assert_eq!(stored.metadata.get("rev"), Some(&json!(2)));
}

#[tokio::test]
async fn update_concept_fields_without_any_field_is_rejected() {
    let fw = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();
    fw.inject_concept("empty", HVec10240::random())
        .await
        .unwrap();

    let result = fw.update_concept_fields("empty", None, None).await;
    assert!(
        matches!(result, Err(MemoryError::InvalidInput { .. })),
        "a no-op update must be rejected instead of bumping modified_at, got {result:?}"
    );
}

#[tokio::test]
async fn update_concept_fields_rejects_oversize_metadata_before_writing_the_vector() {
    let fw = ChaoticSemanticFramework::builder()
        .without_persistence()
        .with_max_metadata_bytes(10)
        .build()
        .await
        .unwrap();
    let original = HVec10240::random();
    fw.inject_concept("atomic", original).await.unwrap();

    let result = fw
        .update_concept_fields(
            "atomic",
            Some(HVec10240::random()),
            Some(HashMap::from([(
                "big".to_string(),
                json!("this metadata payload is far too large"),
            )])),
        )
        .await;

    assert!(
        matches!(result, Err(MemoryError::InvalidInput { .. })),
        "oversize metadata must be rejected, got {result:?}"
    );
    let stored = fw.get_concept("atomic").await.unwrap().unwrap();
    assert_eq!(
        stored.vector, original,
        "a rejected metadata half must not persist the accepted vector half"
    );
}

#[tokio::test]
async fn update_concept_fields_unknown_concept_is_not_found() {
    let fw = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();

    let result = fw
        .update_concept_fields("missing", Some(HVec10240::random()), None)
        .await;
    assert!(
        matches!(result, Err(MemoryError::NotFound { .. })),
        "expected NotFound, got {result:?}"
    );
}

#[cfg(all(feature = "persistence", not(miri)))]
#[tokio::test]
async fn update_concept_fields_records_one_version_per_call() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("fields.db");
    let db_path = db.to_str().unwrap();

    let fw = ChaoticSemanticFramework::builder()
        .with_local_db(db_path)
        .with_version_retention(10)
        .build()
        .await
        .unwrap();
    fw.inject_concept_with_metadata("fields", HVec10240::random(), metadata(1))
        .await
        .unwrap();
    fw.persist().await.unwrap();

    let combined_vector = HVec10240::random();
    fw.update_concept_fields("fields", Some(combined_vector), Some(metadata(2)))
        .await
        .unwrap();
    fw.persist().await.unwrap();
    let vector_only = HVec10240::random();
    fw.update_concept_vector("fields", vector_only)
        .await
        .unwrap();
    fw.persist().await.unwrap();

    let mut history = fw.concept_history("fields", 100).await.unwrap();
    history.sort_by_key(|entry| entry.version);
    let versions: Vec<u64> = history.iter().map(|entry| entry.version).collect();
    assert_eq!(
        versions,
        vec![1, 2, 3],
        "one inject + one combined update + one vector update must record three versions"
    );

    let combined = &history[1];
    assert_eq!(
        combined.vector.unwrap(),
        combined_vector,
        "the combined version must carry the new vector"
    );
    assert_eq!(
        combined.metadata.clone().unwrap(),
        serde_json::json!({ "rev": 2 }),
        "the combined version must also carry the new metadata, not an intermediate state"
    );

    let after_vector_update = &history[2];
    assert_eq!(after_vector_update.vector.unwrap(), vector_only);
    assert_eq!(
        after_vector_update.metadata.clone().unwrap(),
        serde_json::json!({ "rev": 2 }),
        "a vector-only update must not touch the stored metadata"
    );
}

#[cfg(all(feature = "persistence", not(miri)))]
#[tokio::test]
async fn rejected_metadata_leaves_the_durable_vector_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("durable.db");
    let db_path = db.to_str().unwrap();

    let fw = ChaoticSemanticFramework::builder()
        .with_local_db(db_path)
        .with_max_metadata_bytes(10)
        .build()
        .await
        .unwrap();
    let original = HVec10240::random();
    fw.inject_concept("durable", original).await.unwrap();
    fw.persist().await.unwrap();

    let rejected = fw
        .update_concept_fields(
            "durable",
            Some(HVec10240::random()),
            Some(HashMap::from([(
                "big".to_string(),
                json!("this metadata payload is far too large"),
            )])),
        )
        .await;
    assert!(rejected.is_err(), "oversize metadata must be rejected");

    let reopened = ChaoticSemanticFramework::builder()
        .with_local_db(db_path)
        .build()
        .await
        .unwrap();
    let stored = reopened.get_concept("durable").await.unwrap().unwrap();
    assert_eq!(
        stored.vector, original,
        "failed update must not reach the durable rows"
    );
}
