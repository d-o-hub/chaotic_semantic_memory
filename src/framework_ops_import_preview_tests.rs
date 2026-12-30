#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Preview (dry-run) import tests (issue #1207).
//!
//! These live in a separate file from `framework_ops_import_tests.rs` to
//! respect the 500-LOC module ceiling. Helpers are duplicated here so each
//! test file stays self-contained.

use crate::export_payload::{ExportConcept, ExportPayload};
use crate::framework::ChaoticSemanticFramework;
use csm_core_lib::error::MemoryError;
use csm_core_lib::hyperdim::HVec10240;

fn export_concept(id: &str) -> ExportConcept {
    ExportConcept {
        id: id.to_string(),
        vector: HVec10240::random(),
        metadata: std::collections::HashMap::new(),
        created_at: 0,
        modified_at: 0,
        expires_at: None,
        canonical_concept_ids: Vec::new(),
    }
}

fn payload(
    concepts: Vec<ExportConcept>,
    associations: Vec<(String, String, f32)>,
) -> ExportPayload {
    ExportPayload {
        version: env!("CARGO_PKG_VERSION").to_string(),
        exported_at: 0,
        concepts,
        associations,
    }
}

fn write_payload(dir: &std::path::Path, name: &str, payload: &ExportPayload) -> String {
    let path = dir.join(name);
    std::fs::write(&path, serde_json::to_vec(payload).unwrap()).unwrap();
    path.to_str().unwrap().to_string()
}

async fn memory_only_framework() -> ChaoticSemanticFramework {
    ChaoticSemanticFramework::builder()
        .without_persistence()
        .build()
        .await
        .unwrap()
}

async fn framework_with(ids: &[&str]) -> ChaoticSemanticFramework {
    let framework = memory_only_framework().await;
    let concepts: Vec<(String, HVec10240)> = ids
        .iter()
        .map(|id| ((*id).to_string(), HVec10240::random()))
        .collect();
    framework.inject_concepts(&concepts).await.unwrap();
    framework
}

/// Seed A,B and preview an import of B,C in replace mode: one removal (A), one
/// overlap (B), one addition (C). The preview must not modify any state.
#[tokio::test]
async fn replace_preview_reports_removal_overlap_and_addition_without_mutating() {
    let framework = framework_with(&["a", "b"]).await;
    framework.associate("a", "b", 0.5).await.unwrap();

    let payload = payload(
        vec![export_concept("b"), export_concept("c")],
        vec![("b".to_string(), "c".to_string(), 0.7)],
    );
    let directory = tempfile::tempdir().unwrap();
    let path = write_payload(directory.path(), "preview-replace.json", &payload);

    let preview = framework.preview_import_json(&path, false).await.unwrap();
    assert_eq!(preview.namespace, "_default");
    assert_eq!(preview.mode, "replace");
    assert_eq!(preview.concepts_before, 2);
    assert_eq!(preview.concepts_after, 2);
    assert_eq!(preview.new_concepts, 1, "c is new");
    assert_eq!(preview.overlapping_concepts, 1, "b overlaps");
    assert_eq!(preview.removed_concepts, 1, "a is removed in replace mode");
    assert_eq!(preview.associations_before, 1);
    assert_eq!(preview.associations_after, 1);

    assert!(framework.get_concept("a").await.unwrap().is_some());
    assert!(framework.get_concept("b").await.unwrap().is_some());
    assert!(framework.get_concept("c").await.unwrap().is_none());
    assert_eq!(
        framework.get_associations("a").await.unwrap(),
        vec![("b".to_string(), 0.5)]
    );
}

/// Seed A,B and preview an import of B,C in merge mode: zero removals, one
/// overlap, one addition. The preview must not modify any state.
#[tokio::test]
async fn merge_preview_reports_zero_removals_without_mutating() {
    let framework = framework_with(&["a", "b"]).await;
    framework.associate("a", "b", 0.5).await.unwrap();

    let payload = payload(
        vec![export_concept("b"), export_concept("c")],
        vec![("b".to_string(), "c".to_string(), 0.7)],
    );
    let directory = tempfile::tempdir().unwrap();
    let path = write_payload(directory.path(), "preview-merge.json", &payload);

    let preview = framework.preview_import_json(&path, true).await.unwrap();
    assert_eq!(preview.mode, "merge");
    assert_eq!(preview.concepts_before, 2);
    assert_eq!(preview.concepts_after, 3, "a, b, c after merge");
    assert_eq!(preview.new_concepts, 1, "c is new");
    assert_eq!(preview.overlapping_concepts, 1, "b overlaps");
    assert_eq!(preview.removed_concepts, 0, "merge removes nothing");
    assert_eq!(preview.associations_before, 1);
    assert_eq!(preview.associations_after, 2, "a->b kept, b->c added");

    assert!(framework.get_concept("a").await.unwrap().is_some());
    assert!(framework.get_concept("b").await.unwrap().is_some());
    assert!(framework.get_concept("c").await.unwrap().is_none());
    assert_eq!(
        framework.get_associations("a").await.unwrap(),
        vec![("b".to_string(), 0.5)]
    );
    assert_eq!(framework.get_associations("b").await.unwrap(), Vec::new());
}

/// A preview of an invalid payload must fail with the same error as the real
/// import, and must not modify state either.
#[tokio::test]
async fn invalid_preview_rejects_with_the_same_error_and_preserves_state() {
    let framework = framework_with(&["live"]).await;

    let payload = payload(
        vec![export_concept("twice"), export_concept("twice")],
        Vec::new(),
    );
    let directory = tempfile::tempdir().unwrap();
    let path = write_payload(directory.path(), "preview-duplicate.json", &payload);

    let preview_err = framework
        .preview_import_json(&path, false)
        .await
        .expect_err("preview must reject duplicate ids");
    let import_err = framework
        .import_json(&path, false)
        .await
        .expect_err("import must reject duplicate ids");
    assert_eq!(
        preview_err.to_string(),
        import_err.to_string(),
        "preview and apply must agree on validation"
    );

    assert!(framework.get_concept("live").await.unwrap().is_some());
    assert!(framework.get_concept("twice").await.unwrap().is_none());
}

/// A merge preview edge referencing a live endpoint must validate the same way
/// as the real merge import.
#[tokio::test]
async fn merge_preview_resolves_an_endpoint_from_the_live_namespace() {
    let framework = memory_only_framework().await;
    framework
        .inject_concepts(&[("live-target".to_string(), HVec10240::random())])
        .await
        .unwrap();

    let payload = payload(
        vec![export_concept("newcomer")],
        vec![("newcomer".to_string(), "live-target".to_string(), 0.4)],
    );
    let directory = tempfile::tempdir().unwrap();
    let path = write_payload(directory.path(), "preview-merge-live.json", &payload);

    let preview = framework.preview_import_json(&path, true).await.unwrap();
    assert_eq!(preview.new_concepts, 1);
    assert_eq!(preview.overlapping_concepts, 0);
    assert_eq!(preview.removed_concepts, 0);
    assert_eq!(preview.concepts_after, 2);
    assert_eq!(preview.associations_after, 1);

    assert!(framework.get_concept("newcomer").await.unwrap().is_none());
    assert_eq!(
        framework.get_associations("newcomer").await.unwrap(),
        Vec::new()
    );
}

/// A replace preview edge referencing a live endpoint that is not in the
/// payload must fail validation exactly like the real replace import.
#[tokio::test]
async fn replace_preview_rejects_edge_to_live_endpoint_not_in_payload() {
    let framework = memory_only_framework().await;
    framework
        .inject_concepts(&[("live-target".to_string(), HVec10240::random())])
        .await
        .unwrap();

    let payload = payload(
        vec![export_concept("newcomer")],
        vec![("newcomer".to_string(), "live-target".to_string(), 0.4)],
    );
    let directory = tempfile::tempdir().unwrap();
    let path = write_payload(directory.path(), "preview-replace-live.json", &payload);

    let preview_err = framework
        .preview_import_json(&path, false)
        .await
        .expect_err("replace preview must reject an edge to a non-imported concept");
    let import_err = framework
        .import_json(&path, false)
        .await
        .expect_err("replace import must reject an edge to a non-imported concept");
    assert_eq!(preview_err.to_string(), import_err.to_string());
    assert!(
        matches!(
            preview_err,
            MemoryError::NotFound { ref entity, ref id }
                if entity == "Concept" && id == "live-target"
        ),
        "unexpected error: {preview_err:?}"
    );

    assert!(
        framework
            .get_concept("live-target")
            .await
            .unwrap()
            .is_some()
    );
    assert!(framework.get_concept("newcomer").await.unwrap().is_none());
}

/// Preview must work for binary payloads too, with the same counts as JSON.
#[tokio::test]
async fn binary_preview_matches_json_preview_counts() {
    let framework = framework_with(&["a", "b"]).await;

    let payload = payload(
        vec![export_concept("b"), export_concept("c")],
        vec![("b".to_string(), "c".to_string(), 0.7)],
    );
    let directory = tempfile::tempdir().unwrap();

    let json_path = write_payload(directory.path(), "preview-both.json", &payload);
    let binary_path = directory.path().join("preview-both.csmb");
    let binary_payload = crate::export_payload::BinaryExportPayload::from(payload.clone());
    std::fs::write(
        &binary_path,
        crate::export_payload::encode_binary_export(&binary_payload).unwrap(),
    )
    .unwrap();
    let binary_path_str = binary_path.to_str().unwrap().to_string();

    let json_preview = framework
        .preview_import_json(&json_path, false)
        .await
        .unwrap();
    let binary_preview = framework
        .preview_import_binary(&binary_path_str, false)
        .await
        .unwrap();

    assert_eq!(json_preview.concepts_before, binary_preview.concepts_before);
    assert_eq!(json_preview.concepts_after, binary_preview.concepts_after);
    assert_eq!(json_preview.new_concepts, binary_preview.new_concepts);
    assert_eq!(
        json_preview.overlapping_concepts,
        binary_preview.overlapping_concepts
    );
    assert_eq!(
        json_preview.removed_concepts,
        binary_preview.removed_concepts
    );
    assert_eq!(
        json_preview.associations_before,
        binary_preview.associations_before
    );
    assert_eq!(
        json_preview.associations_after,
        binary_preview.associations_after
    );
}

/// Preview in a second namespace must report that namespace's counts and leave
/// the default namespace untouched.
#[tokio::test]
async fn preview_in_second_namespace_reports_its_own_counts() {
    let framework = memory_only_framework().await;
    framework
        .inject_concepts(&[("default-concept".to_string(), HVec10240::random())])
        .await
        .unwrap();
    framework.set_namespace("other").await.unwrap();
    framework
        .inject_concepts(&[("other-a".to_string(), HVec10240::random())])
        .await
        .unwrap();

    let payload = payload(vec![export_concept("other-b")], Vec::new());
    let directory = tempfile::tempdir().unwrap();
    let path = write_payload(directory.path(), "preview-ns.json", &payload);

    let preview = framework.preview_import_json(&path, false).await.unwrap();
    assert_eq!(preview.namespace, "other");
    assert_eq!(preview.concepts_before, 1);
    assert_eq!(preview.concepts_after, 1);
    assert_eq!(preview.new_concepts, 1);
    assert_eq!(preview.overlapping_concepts, 0);
    assert_eq!(
        preview.removed_concepts, 1,
        "other-a removed in replace mode"
    );

    assert!(framework.get_concept("other-a").await.unwrap().is_some());
    assert!(framework.get_concept("other-b").await.unwrap().is_none());
    framework.set_namespace("_default").await.unwrap();
    assert!(
        framework
            .get_concept("default-concept")
            .await
            .unwrap()
            .is_some()
    );
}

/// Preview of an empty payload against a populated store in replace mode
/// reports every existing concept as removed.
#[tokio::test]
async fn replace_preview_of_empty_payload_reports_all_removed() {
    let framework = framework_with(&["a", "b"]).await;

    let payload = payload(Vec::new(), Vec::new());
    let directory = tempfile::tempdir().unwrap();
    let path = write_payload(directory.path(), "preview-empty.json", &payload);

    let preview = framework.preview_import_json(&path, false).await.unwrap();
    assert_eq!(preview.concepts_before, 2);
    assert_eq!(preview.concepts_after, 0);
    assert_eq!(preview.new_concepts, 0);
    assert_eq!(preview.overlapping_concepts, 0);
    assert_eq!(preview.removed_concepts, 2);

    assert!(framework.get_concept("a").await.unwrap().is_some());
    assert!(framework.get_concept("b").await.unwrap().is_some());
}

/// Compare preview counts with the actual import result on independent copies:
/// the preview's concepts_after must equal the real import's resulting count.
#[tokio::test]
async fn preview_counts_match_actual_import_on_independent_copies() {
    for merge in [false, true] {
        let preview_fw = framework_with(&["a", "b"]).await;
        let apply_fw = framework_with(&["a", "b"]).await;

        let payload = payload(
            vec![export_concept("b"), export_concept("c")],
            vec![("b".to_string(), "c".to_string(), 0.7)],
        );
        let directory = tempfile::tempdir().unwrap();
        let path = write_payload(directory.path(), "preview-vs-apply.json", &payload);

        let preview = preview_fw.preview_import_json(&path, merge).await.unwrap();
        let imported = apply_fw.import_json(&path, merge).await.unwrap();
        assert_eq!(imported, 2, "the import reports payload concept count");

        let actual_after = apply_fw.singularity().read().await.len("_default");
        assert_eq!(
            preview.concepts_after, actual_after,
            "preview concepts_after must match the real import result (merge={merge})"
        );

        let actual_assocs = apply_fw
            .singularity()
            .read()
            .await
            .all_associations("_default")
            .len();
        assert_eq!(
            preview.associations_after, actual_assocs,
            "preview associations_after must match the real import result (merge={merge})"
        );
    }
}
