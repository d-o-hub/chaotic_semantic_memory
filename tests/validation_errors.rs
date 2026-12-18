#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Framework validation error branch coverage tests.
//!
//! Covers: concept ID validation (empty, too long, control chars),
//! association strength validation (non-finite, negative),
//! metadata size limit exceeded

use chaotic_semantic_memory::prelude::*;

const NS: &str = "_default";

#[tokio::test]
async fn concept_id_empty_fails() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();

    let result = framework.inject_concept("", HVec10240::random()).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn concept_id_too_long_fails() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();

    // Create an ID longer than MAX_CONCEPT_ID_BYTES (256)
    let long_id = "x".repeat(300);
    let result = framework
        .inject_concept(&long_id, HVec10240::random())
        .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn concept_id_control_characters_fails() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();

    // Create an ID with control characters
    let bad_id = "test\u{0001}id"; // Contains control character
    let result: Result<()> = framework.inject_concept(bad_id, HVec10240::random()).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn association_strength_negative_fails() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();

    framework
        .inject_concept("assoc-neg-1", HVec10240::random())
        .await
        .unwrap();
    framework
        .inject_concept("assoc-neg-2", HVec10240::random())
        .await
        .unwrap();

    let result = framework
        .associate("assoc-neg-1", "assoc-neg-2", -0.5)
        .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn association_strength_infinite_fails() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();

    framework
        .inject_concept("assoc-inf-1", HVec10240::random())
        .await
        .unwrap();
    framework
        .inject_concept("assoc-inf-2", HVec10240::random())
        .await
        .unwrap();

    let result = framework
        .associate("assoc-inf-1", "assoc-inf-2", f32::INFINITY)
        .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn metadata_size_exceeded_fails() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .with_max_metadata_bytes(10) // Very small limit
        .build()
        .await
        .unwrap();

    // Create metadata that exceeds the limit
    let large_metadata = std::collections::HashMap::from([
        ("key1".to_string(), serde_json::json!("value1")),
        ("key2".to_string(), serde_json::json!("value2")),
    ]);

    let result = framework
        .inject_concept_with_metadata("meta-limit", HVec10240::random(), large_metadata)
        .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn top_k_zero_fails() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();

    framework
        .inject_concept("topk-test", HVec10240::random())
        .await
        .unwrap();

    let result = framework.probe(HVec10240::random(), 0).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn batch_size_exceeded_fails() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .with_max_batch_size(2)
        .build()
        .await
        .unwrap();

    // Create a batch larger than the limit
    let concepts: Vec<(String, HVec10240)> = (0..10)
        .map(|i| (format!("batch-{i}"), HVec10240::random()))
        .collect();

    let result = framework.inject_concepts(&concepts).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn update_concept_vector_id_validation_fails() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();

    let result = framework
        .update_concept_vector("", HVec10240::random())
        .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn update_concept_metadata_validation_fails() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .with_max_metadata_bytes(10)
        .build()
        .await
        .unwrap();

    // Invalid ID
    let result = framework
        .update_concept_metadata("", std::collections::HashMap::new())
        .await;
    assert!(result.is_err());

    // Too large metadata
    let large_metadata =
        std::collections::HashMap::from([("key1".to_string(), serde_json::json!("value1"))]);
    let result = framework
        .update_concept_metadata("some-id", large_metadata)
        .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn disassociate_id_validation_fails() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();

    // Invalid 'from'
    let result = framework.disassociate("", "to-id").await;
    assert!(result.is_err());

    // Invalid 'to'
    let result = framework.disassociate("from-id", "").await;
    assert!(result.is_err());
}

#[tokio::test]
async fn clear_associations_id_validation_fails() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap();

    let result = framework.clear_associations("").await;
    assert!(result.is_err());
}

#[tokio::test]
async fn bundle_concepts_strict_batch_size_fails() {
    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .with_max_batch_size(2)
        .build()
        .await
        .unwrap();

    let ids = vec!["c1".to_string(), "c2".to_string(), "c3".to_string()];
    let result = framework.bundle_concepts_strict(&ids).await;
    assert!(result.is_err());
}

#[cfg(feature = "cli")]
#[tokio::test]
async fn run_query_min_score_validation_fails() {
    use chaotic_semantic_memory::cli::args::OutputFormat;
    use chaotic_semantic_memory::cli::args::QueryArgs;
    use chaotic_semantic_memory::cli::commands::query::run_query;

    let base_args = QueryArgs {
        text: "test".to_string(),
        top_k: 10,
        min_score: -0.1,
        confidence_floor: 0.15,
        compact: false,
        code_aware: false,
        namespace: "_default".to_string(),
        provider: None,
        keyword_weight: None,
        semantic_only: false,
        keyword_only: false,
    };

    // Too low
    let mut args = base_args.clone();
    args.min_score = -0.1;
    let result = run_query(args, None, OutputFormat::Table).await;
    assert!(result.is_err());

    // Too high
    let mut args = base_args.clone();
    args.min_score = 1.1;
    let result = run_query(args, None, OutputFormat::Table).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn prune_decayed_associations_strength_validation_fails() {
    let ttl_config = chaotic_semantic_memory::framework_ttl_advanced::TtlConfig {
        association_decay: chaotic_semantic_memory::framework_ttl_advanced::DecayCurve::Step {
            threshold_seconds: 0,
            drop: 1.0,
        },
        ..Default::default()
    };

    let framework = ChaoticSemanticFramework::builder()
        .without_persistence()
        .with_ttl_config(ttl_config)
        .build()
        .await
        .unwrap();

    // Too low threshold
    let result = framework.prune_decayed_associations(-0.1).await;
    assert!(result.is_err());

    // Too high threshold
    let result = framework.prune_decayed_associations(1.1).await;
    assert!(result.is_err());

    // Infinite threshold
    let result = framework.prune_decayed_associations(f32::INFINITY).await;
    assert!(result.is_err());

    // NaN threshold
    let result = framework.prune_decayed_associations(f32::NAN).await;
    assert!(result.is_err());

    // Error must name the `threshold` parameter, not `strength`
    let err = framework
        .prune_decayed_associations(f32::NAN)
        .await
        .unwrap_err();
    let MemoryError::InvalidInput { field, .. } = err else {
        panic!("expected InvalidInput, got: {err:?}");
    };
    assert_eq!(field, "threshold");

    // Inclusive range edges are valid (with no associations, prune returns Ok(0))
    let result = framework.prune_decayed_associations(0.0).await;
    assert!(result.is_ok());
    let result = framework.prune_decayed_associations(1.0).await;
    assert!(result.is_ok());

    // Setup active associations to verify pruning logic and kill cargo-mutants (expect exactly 2 pruned)
    framework
        .inject_concept("assoc-prune-1", HVec10240::random())
        .await
        .unwrap();
    framework
        .inject_concept("assoc-prune-2", HVec10240::random())
        .await
        .unwrap();
    framework
        .inject_concept("assoc-prune-3", HVec10240::random())
        .await
        .unwrap();
    framework
        .associate("assoc-prune-1", "assoc-prune-2", 0.9)
        .await
        .unwrap();
    framework
        .associate("assoc-prune-1", "assoc-prune-3", 0.9)
        .await
        .unwrap();

    // Valid threshold (should be Ok and return exactly 2 pruned associations)
    let result = framework.prune_decayed_associations(0.5).await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), 2);
}

#[cfg(feature = "cli")]
#[tokio::test]
async fn run_query_top_k_validation_fails() {
    use chaotic_semantic_memory::cli::args::OutputFormat;
    use chaotic_semantic_memory::cli::args::QueryArgs;
    use chaotic_semantic_memory::cli::commands::query::run_query;

    let args = QueryArgs {
        text: "test".to_string(),
        top_k: 0,
        min_score: 0.5,
        confidence_floor: 0.15,
        compact: false,
        code_aware: false,
        namespace: "_default".to_string(),
        provider: None,
        keyword_weight: None,
        semantic_only: false,
        keyword_only: false,
    };

    let result = run_query(args, None, OutputFormat::Table).await;
    assert!(result.is_err());
}

#[cfg(feature = "cli")]
#[tokio::test]
async fn run_query_keyword_weight_validation_fails() {
    use chaotic_semantic_memory::cli::args::OutputFormat;
    use chaotic_semantic_memory::cli::args::QueryArgs;
    use chaotic_semantic_memory::cli::commands::query::run_query;

    let base_args = QueryArgs {
        text: "test".to_string(),
        top_k: 10,
        min_score: 0.5,
        confidence_floor: 0.15,
        compact: false,
        code_aware: false,
        namespace: "_default".to_string(),
        provider: None,
        keyword_weight: Some(-0.1),
        semantic_only: false,
        keyword_only: false,
    };

    // Too low
    let mut args = base_args.clone();
    args.keyword_weight = Some(-0.1);
    let result = run_query(args, None, OutputFormat::Table).await;
    assert!(result.is_err());

    // Too high
    let mut args = base_args.clone();
    args.keyword_weight = Some(1.1);
    let result = run_query(args, None, OutputFormat::Table).await;
    assert!(result.is_err());
}

#[cfg(feature = "cli")]
#[tokio::test]
async fn run_query_mutually_exclusive_modes_fail() {
    use chaotic_semantic_memory::cli::args::OutputFormat;
    use chaotic_semantic_memory::cli::args::QueryArgs;
    use chaotic_semantic_memory::cli::commands::query::run_query;

    let args = QueryArgs {
        text: "test".to_string(),
        top_k: 10,
        min_score: 0.5,
        confidence_floor: 0.15,
        compact: false,
        code_aware: false,
        namespace: "_default".to_string(),
        provider: None,
        keyword_weight: None,
        semantic_only: true,
        keyword_only: true,
    };

    let result = run_query(args, None, OutputFormat::Table).await;
    assert!(result.is_err());
}
