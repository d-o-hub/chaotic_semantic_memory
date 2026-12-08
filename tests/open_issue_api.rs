#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use chaotic_semantic_memory::graph_traversal::TraversalConfig;
use chaotic_semantic_memory::metadata_filter::MetadataFilter;
use chaotic_semantic_memory::{ChaoticSemanticFramework, HVec10240, MemoryEvent};
use serde_json::json;
use std::collections::HashMap;

const NS: &str = "_default";

#[tokio::test]
async fn framework_probe_filtered_traverse_and_shortest_path_work() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();

    framework
        .inject_concept_with_metadata(
            "a",
            HVec10240::random(),
            HashMap::from([(String::from("tenant"), json!("alpha"))]),
        )
        .await
        .unwrap();
    framework
        .inject_concept_with_metadata(
            "b",
            HVec10240::random(),
            HashMap::from([(String::from("tenant"), json!("alpha"))]),
        )
        .await
        .unwrap();
    framework
        .inject_concept_with_metadata(
            "c",
            HVec10240::random(),
            HashMap::from([(String::from("tenant"), json!("beta"))]),
        )
        .await
        .unwrap();

    framework.associate("a", "b", 0.9).await.unwrap();
    framework.associate("b", "c", 0.8).await.unwrap();

    let filtered = framework
        .probe_filtered(
            &HVec10240::random(),
            10,
            &MetadataFilter::eq("tenant", "alpha"),
        )
        .await
        .unwrap();
    assert!(filtered.iter().all(|(id, _)| id == "a" || id == "b"));

    let traversal = framework
        .traverse(
            "a",
            TraversalConfig {
                max_depth: 3,
                min_strength: 0.1,
                max_results: 20,
            },
        )
        .await
        .unwrap();
    assert!(traversal.iter().any(|(id, _)| id == "b"));

    let path = framework.shortest_path("a", "c").await.unwrap().unwrap();
    assert_eq!(
        path,
        vec!["a".to_string(), "b".to_string(), "c".to_string()]
    );
}

#[tokio::test]
async fn framework_subscribe_emits_events() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();

    let mut rx = framework.subscribe();
    framework
        .inject_concept("evt", HVec10240::random())
        .await
        .unwrap();

    // Bounded on purpose (issue #1125): an unbounded `recv().await` turns a
    // mutation that drops the emit into a 120 s mutant timeout instead of a
    // caught mutant — the sweep recorded exactly that for `emit_event`.
    let event = tokio::time::timeout(std::time::Duration::from_secs(10), rx.recv())
        .await
        .expect("subscribing must deliver the injected concept's event, not block forever")
        .expect("the event channel must stay open");
    match event {
        MemoryEvent::ConceptInjected { id, .. } => assert_eq!(id, "evt"),
        other => panic!("unexpected event: {other:?}"),
    }
}

#[cfg(feature = "persistence")]
#[tokio::test]
async fn builder_with_version_retention_limits_saved_versions() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("csm_version_retention.db");
    let db_path = db_path.to_str().unwrap().to_string();

    let framework = ChaoticSemanticFramework::builder()
        .with_local_db(db_path.clone())
        .with_version_retention(1)
        .build()
        .await
        .unwrap();

    framework
        .inject_concept("v", HVec10240::random())
        .await
        .unwrap();
    framework
        .update_concept_metadata("v", HashMap::from([(String::from("rev"), json!(1))]))
        .await
        .unwrap();
    framework
        .update_concept_metadata("v", HashMap::from([(String::from("rev"), json!(2))]))
        .await
        .unwrap();

    let db = libsql::Builder::new_local(&db_path).build().await.unwrap();
    let conn = db.connect().unwrap();
    let mut rows = conn
        .query(
            "SELECT COUNT(*) FROM csm_versions WHERE concept_id = ?1",
            libsql::params!["v"],
        )
        .await
        .unwrap();
    let row = rows.next().await.unwrap().unwrap();
    let count: i64 = row.get(0).unwrap();
    assert_eq!(count, 1);

    drop(framework);
}
