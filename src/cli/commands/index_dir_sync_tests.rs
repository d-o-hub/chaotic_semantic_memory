#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::*;
use crate::cli::args::{IndexDirArgs, OutputFormat};
use crate::cli::commands::create_framework_with_namespace;
use std::fs;

#[tokio::test]
async fn sync_retires_only_chunks_index_dir_owns() {
    let temp_dir = tempfile::tempdir().unwrap();
    let doc = temp_dir.path().join("guide.md");
    fs::write(
        &doc,
        "# Guide\n\n## Alpha\nAlpha body\n\n## Beta\nBeta body\n",
    )
    .unwrap();
    let db_path = temp_dir.path().join("owned.db");
    let glob_pat = format!("{}/guide.md", temp_dir.path().display());
    let norm = normalize_source_path(&doc);

    let args = IndexDirArgs {
        namespace: "owned_ns".to_string(),
        glob: vec![glob_pat.clone()],
        heading_level: 2,
        code_aware: false,
        sync: false,
        scope: Some("docs-scope".to_string()),
    };
    run_index_dir(args.clone(), Some(&db_path), OutputFormat::Quiet)
        .await
        .unwrap();

    // Two records that merely point at the managed file: a manual concept and a
    // JSONL import. Neither was produced by index-dir, so neither is its to delete.
    let fw = create_framework_with_namespace(Some(&db_path), "owned_ns")
        .await
        .unwrap();
    for (id, key) in [("manual:1", "source"), ("jsonl:42", "path")] {
        let mut meta = std::collections::HashMap::new();
        meta.insert(key.to_string(), serde_json::Value::String(norm.clone()));
        fw.inject_concept_with_metadata(id, csm_core_lib::hyperdim::HVec10240::random(), meta)
            .await
            .unwrap();
    }

    fs::write(&doc, "# Guide\n\n## Alpha\nAlpha body\n").unwrap();
    let mut sync_args = args;
    sync_args.sync = true;
    let summary = run_index_dir(sync_args.clone(), Some(&db_path), OutputFormat::Quiet)
        .await
        .unwrap();
    assert_eq!(
        summary.chunks_deleted, 1,
        "only the obsolete managed chunk may be deleted"
    );

    let reopened = create_framework_with_namespace(Some(&db_path), "owned_ns")
        .await
        .unwrap();
    let mut ids: Vec<String> = reopened
        .singularity()
        .read()
        .await
        .all_concepts("owned_ns")
        .iter()
        .map(|c| c.id.clone())
        .collect();
    ids.sort();
    let mut expected = vec![
        format!("md:{norm}:2:0"),
        "jsonl:42".to_string(),
        "manual:1".to_string(),
    ];
    expected.sort();
    assert_eq!(
        ids, expected,
        "the owned chunk and both foreign records survive"
    );

    let second = run_index_dir(sync_args, Some(&db_path), OutputFormat::Quiet)
        .await
        .unwrap();
    assert_eq!(
        second.chunks_deleted, 0,
        "a second identical sync has nothing left to retire"
    );
    assert_eq!(second.chunks_replaced, 1);
    let after_second = reopened.singularity().read().await.all_concepts("owned_ns");
    let mut second_ids: Vec<String> = after_second.iter().map(|c| c.id.clone()).collect();
    second_ids.sort();
    assert_eq!(
        second_ids, expected,
        "ids stay stable across repeated syncs"
    );
}

#[tokio::test]
async fn sync_scope_a_preserves_scope_b_and_other_namespaces() {
    let temp_dir = tempfile::tempdir().unwrap();
    let scope_a_file = temp_dir.path().join("a.md");
    let scope_b_file = temp_dir.path().join("b.md");
    fs::write(&scope_a_file, "# A\n\n## One\nalpha one\n").unwrap();
    fs::write(&scope_b_file, "# B\n\n## One\nbeta one\n").unwrap();
    let db_path = temp_dir.path().join("scopes.db");
    let dir_glob = format!("{}/*.md", temp_dir.path().display());
    let a_glob = format!("{}/a.md", temp_dir.path().display());
    let b_glob = format!("{}/b.md", temp_dir.path().display());
    let norm_a = normalize_source_path(&scope_a_file);
    let norm_b = normalize_source_path(&scope_b_file);

    let mut scope_a_args = IndexDirArgs {
        namespace: "scope_ns".to_string(),
        glob: vec![a_glob],
        heading_level: 2,
        code_aware: false,
        sync: false,
        scope: Some("scope-a".to_string()),
    };
    run_index_dir(scope_a_args.clone(), Some(&db_path), OutputFormat::Quiet)
        .await
        .unwrap();

    // A different run owns b.md under its own explicit scope.
    let scope_b_args = IndexDirArgs {
        namespace: "scope_ns".to_string(),
        glob: vec![b_glob.clone()],
        heading_level: 2,
        code_aware: false,
        sync: false,
        scope: Some("scope-b".to_string()),
    };
    run_index_dir(scope_b_args, Some(&db_path), OutputFormat::Quiet)
        .await
        .unwrap();

    // A record in another namespace, owned and carrying scope-a, but never part of
    // this run's namespace.
    let other = create_framework_with_namespace(Some(&db_path), "other_ns")
        .await
        .unwrap();
    let mut meta = std::collections::HashMap::new();
    meta.insert(
        "source".to_string(),
        serde_json::Value::String(norm_a.clone()),
    );
    meta.insert(
        "scope".to_string(),
        serde_json::Value::String("scope-a".to_string()),
    );
    meta.insert(
        "producer".to_string(),
        serde_json::Value::String("index-dir".to_string()),
    );
    other
        .inject_concept_with_metadata(
            format!("md:{norm_a}:2:0"),
            csm_core_lib::hyperdim::HVec10240::random(),
            meta,
        )
        .await
        .unwrap();

    fs::remove_file(&scope_a_file).unwrap();
    fs::remove_file(&scope_b_file).unwrap();

    scope_a_args.glob = vec![dir_glob];
    scope_a_args.sync = true;
    let summary = run_index_dir(scope_a_args, Some(&db_path), OutputFormat::Quiet)
        .await
        .unwrap();
    assert_eq!(
        summary.chunks_deleted, 1,
        "only scope-a's own chunk is retired"
    );

    let reopened = create_framework_with_namespace(Some(&db_path), "scope_ns")
        .await
        .unwrap();
    let ids: Vec<String> = reopened
        .singularity()
        .read()
        .await
        .all_concepts("scope_ns")
        .iter()
        .map(|c| c.id.clone())
        .collect();
    assert_eq!(
        ids,
        vec![format!("md:{norm_b}:2:0")],
        "scope-b's record survives a scope-a glob match"
    );

    let other_ids: Vec<String> = other
        .singularity()
        .read()
        .await
        .all_concepts("other_ns")
        .iter()
        .map(|c| c.id.clone())
        .collect();
    assert_eq!(
        other_ids,
        vec![format!("md:{norm_a}:2:0")],
        "another namespace keeps its own records"
    );
}
