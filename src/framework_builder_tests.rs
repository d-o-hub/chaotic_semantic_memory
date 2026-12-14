//! Unit tests for the `FrameworkBuilder` disabled-persistence contracts and parameter clamping.
//!
//! Kept in a separate `#[cfg(test)]` module so `src/framework_builder.rs`
//! stays under the 500-LOC gate while the `--lib` mutation profile still
//! compiles and runs these tests (integration tests under `tests/` do not
//! run under `--lib`).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::*;

#[cfg(not(feature = "persistence"))]
#[tokio::test]
async fn builder_rejects_configured_db_when_persistence_disabled() {
    // ADR-0094: recorded DB config must fail build(), killing
    // with_local_db -> Default::default() and || -> && mutants.
    let err = crate::FrameworkBuilder::new()
        .with_local_db("/tmp/x.db")
        .build()
        .await
        .err()
        .expect("configured DB must be rejected");
    assert!(format!("{err}").contains("persistence is disabled"));
}

#[cfg(not(feature = "persistence"))]
#[tokio::test]
async fn builder_rejects_configured_turso_when_persistence_disabled() {
    // Kills with_turso -> Default::default(): db_token alone must fail.
    let err = crate::FrameworkBuilder::new()
        .with_turso("libsql://x", "tok")
        .build()
        .await
        .err()
        .expect("configured Turso must be rejected");
    assert!(format!("{err}").contains("persistence is disabled"));
}

#[test]
fn test_max_associations_per_concept_clamping() {
    let limit = crate::framework_validation::MAX_ASSOCIATIONS_PER_CONCEPT_LIMIT;

    let builder = FrameworkBuilder::new().with_max_associations_per_concept(limit + 1);
    assert_eq!(builder.config.max_associations_per_concept, Some(limit));

    let builder = FrameworkBuilder::new().with_max_associations_per_concept(limit);
    assert_eq!(builder.config.max_associations_per_concept, Some(limit));

    let builder = FrameworkBuilder::new().with_max_associations_per_concept(limit - 1);
    assert_eq!(builder.config.max_associations_per_concept, Some(limit - 1));
}

#[test]
fn test_with_chaos_strength_clamping() {
    let b = FrameworkBuilder::new().with_chaos_strength(1.5);
    assert!((b.config.chaos_strength - 1.0).abs() < f32::EPSILON);

    let b = FrameworkBuilder::new().with_chaos_strength(-0.5);
    assert!((b.config.chaos_strength - 0.0).abs() < f32::EPSILON);

    let b = FrameworkBuilder::new().with_chaos_strength(f32::NAN);
    assert!((b.config.chaos_strength - 0.0).abs() < f32::EPSILON);

    let b = FrameworkBuilder::new().with_chaos_strength(f32::INFINITY);
    assert!((b.config.chaos_strength - 0.0).abs() < f32::EPSILON);

    let b = FrameworkBuilder::new().with_chaos_strength(0.5);
    assert!((b.config.chaos_strength - 0.5).abs() < f32::EPSILON);
}

#[tokio::test]
async fn build_default_bruteforce_ok() {
    let fw = FrameworkBuilder::new()
        .without_persistence()
        .build()
        .await
        .expect("default BruteForce backend must build");
    fw.inject_concept("c1", csm_core_lib::HVec10240::random())
        .await
        .expect("inject on default backend");
}

// ── #1147: an invalid namespace fails the build instead of falling back ──
//
// `with_namespace` used to warn and keep `_default`, so `csm delete
// --namespace <129 bytes> <id>` deleted the `_default` record. The tests below
// pin the failing sides (empty, over-long, over-long multibyte, control
// character, invalid-then-valid and valid-then-invalid repetitions) and the
// passing sides (omitted, boundary-length, multibyte-at-boundary).

fn builder_with_namespace(ns: &str) -> FrameworkBuilder {
    FrameworkBuilder::new()
        .without_persistence()
        .with_namespace(ns)
}

/// Every rejection path must fail at `build()`, not at first use, and must name
/// the offending field so the CLI can surface it as a validation error.
async fn assert_namespace_rejected(builder: FrameworkBuilder) {
    let err = builder
        .build()
        .await
        .err()
        .expect("invalid namespace must fail the build");
    let msg = format!("{err}");
    assert!(
        msg.contains("namespace"),
        "error must name the namespace field, got: {msg}"
    );
}

#[tokio::test]
async fn builder_rejects_empty_namespace() {
    assert_namespace_rejected(builder_with_namespace("")).await;
}

#[tokio::test]
async fn builder_rejects_overlong_namespace() {
    // 129 bytes: one past MAX_NAMESPACE_BYTES, the exact `--namespace` value the
    // CLI reproduction used.
    assert_namespace_rejected(builder_with_namespace(&"a".repeat(129))).await;
}

#[tokio::test]
async fn builder_rejects_overlong_multibyte_namespace() {
    // 65 two-byte code points = 130 bytes: the limit is a *byte* budget, so a
    // character count must not admit this.
    assert_namespace_rejected(builder_with_namespace(&"é".repeat(65))).await;
}

#[tokio::test]
async fn builder_rejects_control_character_namespace() {
    assert_namespace_rejected(builder_with_namespace("bad\nns")).await;
}

#[tokio::test]
async fn builder_rejects_invalid_final_namespace_value() {
    // Repeated calls: the last value wins, and it is the one validated.
    let builder = FrameworkBuilder::new()
        .without_persistence()
        .with_namespace("valid-ns")
        .with_namespace("a".repeat(129));
    assert_namespace_rejected(builder).await;
}

#[tokio::test]
async fn builder_accepts_valid_namespace_after_an_invalid_one() {
    let fw = FrameworkBuilder::new()
        .without_persistence()
        .with_namespace("a".repeat(129))
        .with_namespace("valid-ns")
        .build()
        .await
        .expect("a valid final value must build");
    assert_eq!(fw.namespace().await, "valid-ns");
}

#[tokio::test]
async fn builder_default_namespace_is_default_when_omitted() {
    let fw = FrameworkBuilder::new()
        .without_persistence()
        .build()
        .await
        .expect("omitted namespace keeps the implicit default");
    assert_eq!(fw.namespace().await, "_default");
}

#[tokio::test]
async fn builder_accepts_namespace_at_the_byte_boundary() {
    let ns = "a".repeat(crate::framework_validation::MAX_NAMESPACE_BYTES);
    let fw = FrameworkBuilder::new()
        .without_persistence()
        .with_namespace(&ns)
        .build()
        .await
        .expect("128 bytes is the documented maximum, not an exclusive bound");
    assert_eq!(fw.namespace().await, ns);

    // 64 two-byte code points are exactly 128 bytes and must build too.
    let multibyte = "é".repeat(crate::framework_validation::MAX_NAMESPACE_BYTES / 2);
    assert_eq!(
        multibyte.len(),
        crate::framework_validation::MAX_NAMESPACE_BYTES
    );
    let fw = FrameworkBuilder::new()
        .without_persistence()
        .with_namespace(&multibyte)
        .build()
        .await
        .expect("128 bytes of multibyte namespace must build");
    assert_eq!(fw.namespace().await, multibyte);
}
