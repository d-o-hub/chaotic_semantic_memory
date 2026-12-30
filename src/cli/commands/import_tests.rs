#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::*;
use csm_core_lib::hyperdim::HVec10240;
use tempfile::{TempDir, tempdir};

fn args(input: std::path::PathBuf, dry_run: bool) -> ImportArgs {
    ImportArgs {
        namespace: "_default".to_string(),
        input,
        format: ImportFormat::Auto,
        merge: false,
        dry_run,
    }
}

/// Export a one-concept store to `dir` and return the export path.
async fn export_one(dir: &TempDir) -> std::path::PathBuf {
    let db = dir.path().join("seed.db");
    let out = dir.path().join("seed.json");
    let fw = create_framework_with_namespace(Some(&db), "_default")
        .await
        .unwrap();
    fw.inject_concept("seeded", HVec10240::zero())
        .await
        .unwrap();
    fw.export_json(&out.to_string_lossy()).await.unwrap();
    out
}

async fn concept_count(db: &Path) -> usize {
    let fw = create_framework_for_preview(Some(db), "_default")
        .await
        .unwrap();
    fw.ensure_namespace_loaded("_default").await.unwrap();
    fw.stats().await.unwrap().concept_count
}

#[tokio::test]
async fn preview_leaves_missing_database_absent_and_real_import_writes_it() {
    let dir = tempdir().unwrap();
    let input = export_one(&dir).await;
    let db = dir.path().join("target.db");

    run_import(args(input.clone(), true), Some(&db), OutputFormat::Quiet)
        .await
        .unwrap();
    assert!(!db.exists(), "dry run must not create the database");

    run_import(args(input, false), Some(&db), OutputFormat::Quiet)
        .await
        .unwrap();
    assert_eq!(concept_count(&db).await, 1);
}

#[tokio::test]
async fn preview_framework_opens_an_existing_database() {
    let dir = tempdir().unwrap();
    export_one(&dir).await;
    assert_eq!(concept_count(&dir.path().join("seed.db")).await, 1);
}

#[tokio::test]
async fn preview_reports_unsupported_binary_version_as_incompatible() {
    let dir = tempdir().unwrap();
    let input = dir.path().join("future.bin");
    let fw = create_framework_for_preview(None, "_default")
        .await
        .unwrap();
    fw.export_binary(&input.to_string_lossy()).await.unwrap();
    let mut bytes = std::fs::read(&input).unwrap();
    bytes[8] = u8::MAX;
    std::fs::write(&input, bytes).unwrap();

    let err = run_import(args(input, true), None, OutputFormat::Quiet)
        .await
        .unwrap_err();
    assert!(
        err.to_string().contains("incompatible or corrupted"),
        "{err}"
    );
}
