#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crate::framework::ChaoticSemanticFramework;
use crate::metadata_filter::MetadataFilter;
use csm_core_lib::hyperdim::HVec10240;

#[tokio::test]
async fn expired_top_match_does_not_consume_exact_or_filtered_top_k() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();
    let query = HVec10240::zero();
    framework
        .inject_concept_with_ttl("expired", query, 0)
        .await
        .unwrap();
    framework
        .inject_concept("active", HVec10240::random())
        .await
        .unwrap();

    assert_eq!(
        framework.probe(query, 1).await.unwrap()[0].0,
        "active",
        "an expired exact match must not occupy the only result slot"
    );
    let filter = MetadataFilter::Not(Box::new(MetadataFilter::exists("excluded")));
    assert_eq!(
        framework.probe_filtered(&query, 1, &filter).await.unwrap()[0].0,
        "active",
        "expiry filtering must run before metadata-filtered top-k selection"
    );
}

#[cfg(all(not(target_arch = "wasm32"), feature = "persistence"))]
#[tokio::test]
async fn durable_purge_removes_expired_concepts_and_edges_before_reload() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("purge.db");
    let db = db_path.to_str().unwrap();
    let framework = ChaoticSemanticFramework::builder()
        .with_local_db(db)
        .build()
        .await
        .unwrap();
    framework
        .inject_concept_with_ttl("expired", HVec10240::zero(), 0)
        .await
        .unwrap();
    framework
        .inject_concept("active", HVec10240::random())
        .await
        .unwrap();
    framework.associate("expired", "active", 0.8).await.unwrap();

    assert_eq!(framework.purge_expired().await.unwrap(), 1);
    assert!(framework.get_concept("expired").await.unwrap().is_none());
    drop(framework);

    let reloaded = ChaoticSemanticFramework::builder()
        .with_local_db(db)
        .build()
        .await
        .unwrap();
    assert!(reloaded.get_concept("expired").await.unwrap().is_none());
    assert!(reloaded.get_concept("active").await.unwrap().is_some());
    assert!(
        reloaded
            .get_associations("expired")
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn cascading_purge_removes_the_dependents_of_an_expired_concept() {
    use crate::framework_ttl_advanced::TtlConfig;

    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .with_ttl_config(TtlConfig {
            cascading_purge: true,
            ..TtlConfig::default()
        })
        .build()
        .await
        .unwrap();
    framework
        .inject_concept_with_ttl("expired", HVec10240::zero(), 0)
        .await
        .unwrap();
    framework
        .inject_concept("dependent", HVec10240::random())
        .await
        .unwrap();
    framework
        .associate("expired", "dependent", 0.8)
        .await
        .unwrap();

    assert_eq!(
        framework.purge_expired().await.unwrap(),
        2,
        "cascading purge must follow the expired concept's outgoing edges"
    );
    assert!(framework.get_concept("expired").await.unwrap().is_none());
    assert!(
        framework.get_concept("dependent").await.unwrap().is_none(),
        "a concept whose only incoming association expired must be cascaded away"
    );
}

#[tokio::test]
async fn purge_counts_the_concepts_it_removed_and_skips_dangling_edges() {
    use crate::framework_ttl_advanced::TtlConfig;

    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .with_ttl_config(TtlConfig {
            cascading_purge: true,
            ..TtlConfig::default()
        })
        .build()
        .await
        .unwrap();
    framework
        .inject_concept_with_ttl("expired", HVec10240::zero(), 0)
        .await
        .unwrap();
    framework
        .inject_concept("removed-by-hand", HVec10240::random())
        .await
        .unwrap();
    framework
        .associate("expired", "removed-by-hand", 0.8)
        .await
        .unwrap();

    // Drop the target from memory only, so the expired concept keeps an outgoing
    // edge whose target is absent everywhere the purge looks.
    {
        let singularity = framework.singularity();
        let mut store = singularity.write().await;
        store.delete("_default", "removed-by-hand").unwrap();
    }

    assert_eq!(
        framework.purge_expired().await.unwrap(),
        1,
        "a dangling edge must not be counted as a removal"
    );
    assert!(framework.get_concept("expired").await.unwrap().is_none());
    assert_eq!(
        framework.purge_expired().await.unwrap(),
        0,
        "nothing left to expire"
    );
}
