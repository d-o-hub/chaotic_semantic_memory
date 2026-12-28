#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crate::export_payload::{ExportConcept, ExportPayload};
use crate::framework::ChaoticSemanticFramework;
use crate::snapshot_publish::faults::{self, Fault};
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

/// `apply_import_payload` rejects a payload before it touches memory, so each
/// rejection test below asserts the exact error variant *and* the untouched
/// state: a guard whose removal still produces an `Err` (from a later `inject`)
/// must not pass. `tests/**` cannot kill those mutants — the mutation gate runs
/// `--lib` only — so these assertions live in the lib target.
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

#[tokio::test]
async fn invalid_memory_only_replace_import_preserves_concepts_and_associations() {
    let framework = memory_only_framework().await;
    let first_vector = HVec10240::random();
    let second_vector = HVec10240::random();
    framework
        .inject_concepts(&[
            ("existing-a".to_string(), first_vector),
            ("existing-b".to_string(), second_vector),
        ])
        .await
        .unwrap();
    framework
        .associate("existing-a", "existing-b", 0.6)
        .await
        .unwrap();

    let payload = payload(
        vec![export_concept("replacement")],
        vec![("replacement".to_string(), "missing".to_string(), 0.7)],
    );
    let directory = tempfile::tempdir().unwrap();
    let path = write_payload(directory.path(), "invalid-memory-replace.json", &payload);

    assert!(
        framework.import_json(&path, false).await.is_err(),
        "an association naming a concept that is neither imported nor live must reject the import"
    );
    assert_eq!(
        framework
            .get_concept("existing-a")
            .await
            .unwrap()
            .unwrap()
            .vector,
        first_vector
    );
    assert_eq!(
        framework
            .get_concept("existing-b")
            .await
            .unwrap()
            .unwrap()
            .vector,
        second_vector
    );
    assert!(
        framework
            .get_concept("replacement")
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        framework.get_associations("existing-a").await.unwrap(),
        vec![("existing-b".to_string(), 0.6)]
    );
}

#[tokio::test]
async fn duplicate_concept_id_rejects_the_import_with_the_validation_error() {
    let framework = memory_only_framework().await;
    let live_vector = HVec10240::random();
    framework
        .inject_concepts(&[("live".to_string(), live_vector)])
        .await
        .unwrap();

    let payload = payload(
        vec![export_concept("twice"), export_concept("twice")],
        Vec::new(),
    );
    let directory = tempfile::tempdir().unwrap();
    let path = write_payload(directory.path(), "duplicate-concept.json", &payload);

    let error = framework
        .import_json(&path, false)
        .await
        .expect_err("the same id twice in one payload is not a last-write-wins import");
    assert!(
        matches!(
            error,
            MemoryError::InvalidInput { ref field, ref reason }
                if field == "import_data" && reason.contains("duplicate concept id: twice")
        ),
        "unexpected error: {error:?}"
    );

    assert_eq!(
        framework.get_concept("live").await.unwrap().unwrap().vector,
        live_vector
    );
    assert!(framework.get_concept("twice").await.unwrap().is_none());
}

#[tokio::test]
async fn duplicate_association_edge_rejects_the_import_with_the_validation_error() {
    let framework = memory_only_framework().await;
    framework
        .inject_concepts(&[("live".to_string(), HVec10240::random())])
        .await
        .unwrap();

    let payload = payload(
        vec![export_concept("a"), export_concept("b")],
        vec![
            ("a".to_string(), "b".to_string(), 0.5),
            ("a".to_string(), "b".to_string(), 0.9),
        ],
    );
    let directory = tempfile::tempdir().unwrap();
    let path = write_payload(directory.path(), "duplicate-association.json", &payload);

    let error = framework
        .import_json(&path, false)
        .await
        .expect_err("a repeated edge must reject the payload, not silently keep one strength");
    assert!(
        matches!(
            error,
            MemoryError::InvalidInput { ref field, ref reason }
                if field == "import_data" && reason.contains("duplicate association: a -> b")
        ),
        "unexpected error: {error:?}"
    );

    assert!(framework.get_concept("a").await.unwrap().is_none());
    assert!(framework.get_concept("b").await.unwrap().is_none());
    assert_eq!(
        framework.get_associations("live").await.unwrap(),
        Vec::new()
    );
}

#[tokio::test]
async fn merge_import_resolves_an_endpoint_from_the_live_namespace() {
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
    let path = write_payload(directory.path(), "merge-live-endpoint.json", &payload);

    assert_eq!(
        framework.import_json(&path, true).await.unwrap(),
        1,
        "a merge import counts the imported concepts"
    );
    assert_eq!(
        framework.get_associations("newcomer").await.unwrap(),
        vec![("live-target".to_string(), 0.4)]
    );
    assert!(
        framework
            .get_concept("live-target")
            .await
            .unwrap()
            .is_some(),
        "merge must keep the concepts already live"
    );
}

#[tokio::test]
async fn backup_and_restore_refuse_a_memory_only_framework() {
    // Both wrappers resolve `self.persistence` before touching the disk, so the
    // contract "no persistence, no backup file" is what the gate can see. Without a
    // lib-target assertion, replacing either body with `Ok(())` reported success.
    let framework = memory_only_framework().await;
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().join("backup.db");
    let target_str = target.to_str().unwrap();

    let error = framework.backup(target_str).await.unwrap_err();
    assert!(
        matches!(error, MemoryError::UnsupportedOperation(_)),
        "backup without persistence must report UnsupportedOperation, got {error:?}"
    );
    let error = framework.restore(target_str).await.unwrap_err();
    assert!(
        matches!(error, MemoryError::UnsupportedOperation(_)),
        "restore without persistence must report UnsupportedOperation, got {error:?}"
    );
    assert!(
        !target.exists(),
        "a refused backup must not leave a destination file behind"
    );
}

/// Which export/import pair a publication case drives. The two formats share one
/// publication helper, so a fix in only one of them is the defect this parameter
/// exists to catch.
#[derive(Clone, Copy, Debug)]
enum Format {
    Json,
    Binary,
}

impl Format {
    const fn file_name(self) -> &'static str {
        match self {
            Self::Json => "export.json",
            Self::Binary => "export.csmb",
        }
    }
}

async fn export(
    framework: &ChaoticSemanticFramework,
    format: Format,
    path: &str,
) -> csm_core_lib::error::Result<()> {
    match format {
        Format::Json => framework.export_json(path).await,
        Format::Binary => framework.export_binary(path).await,
    }
}

async fn import(
    framework: &ChaoticSemanticFramework,
    format: Format,
    path: &str,
) -> csm_core_lib::error::Result<usize> {
    match format {
        Format::Json => framework.import_json(path, false).await,
        Format::Binary => framework.import_binary(path, false).await,
    }
}

fn directory_entries(directory: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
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

/// Export a valid snapshot, then make the next export to the same destination fail
/// in `fault`. The previous snapshot must still be on disk, still import, and no
/// temporary file may survive the handled error.
async fn a_failed_publication_preserves_the_previous_snapshot(format: Format, fault: Fault) {
    let directory = tempfile::tempdir().unwrap();
    let target = directory
        .path()
        .canonicalize()
        .unwrap()
        .join(format.file_name());
    let target_str = target.to_str().unwrap().to_string();

    let first = framework_with(&["kept"]).await;
    export(&first, format, &target_str).await.unwrap();
    let published = std::fs::read(&target).unwrap();

    let replacement = framework_with(&["replacement"]).await;
    let _armed = faults::arm(&target, fault);
    let error = export(&replacement, format, &target_str)
        .await
        .expect_err("an exported snapshot cannot be published by a failing write");
    assert!(
        matches!(error, MemoryError::Io(_)),
        "the export must surface the publication failure, got {error:?}"
    );

    assert_eq!(
        std::fs::read(&target).unwrap(),
        published,
        "the destination must still hold the bytes of the previous export"
    );
    assert_eq!(
        directory_entries(directory.path()),
        vec![format.file_name().to_string()],
        "a handled publication failure must not leave its temporary file behind"
    );

    let reader = memory_only_framework().await;
    assert_eq!(
        import(&reader, format, &target_str).await.unwrap(),
        1,
        "the preserved snapshot must still be importable"
    );
    assert!(
        reader.get_concept("kept").await.unwrap().is_some(),
        "the preserved snapshot must be the one that imported before the failure"
    );
    assert!(
        reader.get_concept("replacement").await.unwrap().is_none(),
        "the failed export must not have reached the destination"
    );
}

#[tokio::test]
async fn export_json_short_write_preserves_the_previous_snapshot() {
    a_failed_publication_preserves_the_previous_snapshot(Format::Json, Fault::ShortWrite).await;
}

#[tokio::test]
async fn export_json_replacement_failure_preserves_the_previous_snapshot() {
    a_failed_publication_preserves_the_previous_snapshot(Format::Json, Fault::ReplaceFailure).await;
}

#[tokio::test]
async fn export_binary_short_write_preserves_the_previous_snapshot() {
    a_failed_publication_preserves_the_previous_snapshot(Format::Binary, Fault::ShortWrite).await;
}

#[tokio::test]
async fn export_binary_replacement_failure_preserves_the_previous_snapshot() {
    a_failed_publication_preserves_the_previous_snapshot(Format::Binary, Fault::ReplaceFailure)
        .await;
}

#[tokio::test]
async fn a_successful_export_replaces_the_previous_snapshot_for_both_formats() {
    for format in [Format::Json, Format::Binary] {
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join(format.file_name());
        let target_str = target.to_str().unwrap();

        export(&framework_with(&["first"]).await, format, target_str)
            .await
            .unwrap();
        export(&framework_with(&["second"]).await, format, target_str)
            .await
            .unwrap();

        let reader = memory_only_framework().await;
        assert_eq!(
            import(&reader, format, target_str).await.unwrap(),
            1,
            "{format:?} must round-trip the replacement snapshot alone"
        );
        assert!(reader.get_concept("second").await.unwrap().is_some());
        assert!(reader.get_concept("first").await.unwrap().is_none());
        assert_eq!(
            directory_entries(directory.path()),
            vec![format.file_name().to_string()],
            "{format:?} must leave no temporary file next to the snapshot"
        );
    }
}

/// Excluded from Miri for the reason the helper-level case gives: a multi-threaded
/// runtime and real renames, whose atomicity belongs to the kernel.
#[cfg(not(miri))]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_exports_to_one_destination_publish_one_complete_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().join("export.json");
    let target_str = target.to_str().unwrap().to_string();

    let mut tasks = Vec::new();
    for writer in 0..4 {
        let target_str = target_str.clone();
        tasks.push(tokio::spawn(async move {
            let ids: Vec<String> = (0..5).map(|index| format!("{writer}-{index}")).collect();
            let borrowed: Vec<&str> = ids.iter().map(String::as_str).collect();
            let framework = framework_with(&borrowed).await;
            export(&framework, Format::Json, &target_str).await.unwrap();
            writer
        }));
    }
    for task in tasks {
        task.await.unwrap();
    }

    let reader = memory_only_framework().await;
    let imported = import(&reader, Format::Json, &target_str).await.unwrap();
    assert_eq!(
        imported, 5,
        "the destination must decode as one writer's complete payload, not a mix of two"
    );
    let mut survivor = None;
    for writer in 0..4 {
        let mut complete = true;
        for index in 0..5 {
            if reader
                .get_concept(&format!("{writer}-{index}"))
                .await
                .unwrap()
                .is_none()
            {
                complete = false;
                break;
            }
        }
        if complete {
            survivor = Some(writer);
            break;
        }
    }
    assert!(
        survivor.is_some(),
        "the published snapshot must be one writer's complete set of concepts"
    );
    assert_eq!(
        directory_entries(directory.path()),
        vec!["export.json".to_string()],
        "concurrent exporters must each clean up their own temporary file"
    );
}
