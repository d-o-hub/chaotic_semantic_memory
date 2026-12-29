#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Binary-level tests for `csm import --dry-run` (issue #1207).
//!
//! Each test drives the built `csm` binary against disposable databases and
//! parses the entire stdout as one JSON text, matching the output contract
//! from #1204: one JSON object per invocation, no trailing data.

use assert_cmd::Command;
use assert_cmd::cargo::cargo_bin_cmd;
use std::io::Write;
use std::path::Path;
use tempfile::{NamedTempFile, TempDir};

fn csm() -> Command {
    let mut cmd = cargo_bin_cmd!("csm");
    cmd.current_dir(std::env::current_dir().expect("should have current dir"));
    cmd
}

fn db() -> NamedTempFile {
    NamedTempFile::new().unwrap()
}

/// Build a JSON export payload file with the given concept ids and
/// associations, using the same wire format as `csm export`.
fn write_export_json(
    dir: &TempDir,
    name: &str,
    ids: &[&str],
    associations: &[(&str, &str, f32)],
) -> std::path::PathBuf {
    let concepts: Vec<serde_json::Value> = ids
        .iter()
        .map(|id| {
            serde_json::json!({
                "id": id,
                "vector": vec![0.0f32; 10240],
                "metadata": {},
                "created_at": 0,
                "modified_at": 0,
                "expires_at": null,
                "canonical_concept_ids": [],
            })
        })
        .collect();
    let assocs: Vec<serde_json::Value> = associations
        .iter()
        .map(|(from, to, strength)| serde_json::json!([from, to, strength]))
        .collect();
    let payload = serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "exported_at": 0,
        "concepts": concepts,
        "associations": assocs,
    });
    let path = dir.path().join(name);
    std::fs::write(&path, serde_json::to_vec_pretty(&payload).unwrap()).unwrap();
    path
}

/// Inject concepts into a database via the CLI, then export to a JSON file.
fn seed_and_export(db_path: &Path, ids: &[&str], export_path: &Path) {
    for id in ids {
        csm()
            .arg("--database")
            .arg(db_path)
            .arg("inject")
            .arg(id)
            .assert()
            .success();
    }
    csm()
        .arg("--database")
        .arg(db_path)
        .arg("export")
        .arg("-o")
        .arg(export_path)
        .assert()
        .success();
}

/// Run `csm import <file> --dry-run --output-format json` and parse the entire
/// stdout as a single JSON object.
fn dry_run_json(db_path: &Path, import_path: &Path, merge: bool) -> serde_json::Value {
    let mut cmd = csm();
    cmd.arg("--database")
        .arg(db_path)
        .arg("--output-format")
        .arg("json")
        .arg("import")
        .arg(import_path)
        .arg("--dry-run");
    if merge {
        cmd.arg("--merge");
    }
    let output = cmd.assert().success().get_output().stdout.clone();
    serde_json::from_slice(&output).expect("stdout must be exactly one JSON object")
}

#[test]
fn dry_run_replace_reports_removal_overlap_and_addition() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let seed_path = dir.path().join("seed.json");
    let import_path = dir.path().join("import.json");

    // Seed A,B via CLI export.
    seed_and_export(&db_path, &["a", "b"], &seed_path);

    // Build an import payload with B,C (overlap=B, new=C, removed=A).
    // Reuse the seed export and modify it: replace "a" with "c".
    let seed_content = std::fs::read_to_string(&seed_path).unwrap();
    let import_content = seed_content.replace("\"a\"", "\"c\"");
    std::fs::write(&import_path, import_content).unwrap();

    let result = dry_run_json(&db_path, &import_path, false);
    assert_eq!(result["dry_run"], true);
    assert_eq!(result["mode"], "replace");
    assert_eq!(result["format"], "json");
    assert_eq!(result["concepts_before"], 2);
    assert_eq!(result["concepts_after"], 2);
    assert_eq!(result["new_concepts"], 1, "c is new");
    assert_eq!(result["overlapping_concepts"], 1, "b overlaps");
    assert_eq!(result["removed_concepts"], 1, "a is removed");

    // Verify the database is unchanged: a and b still exist, c does not.
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("get")
        .arg("a")
        .assert()
        .success();
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("get")
        .arg("b")
        .assert()
        .success();
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("get")
        .arg("c")
        .assert()
        .failure();
}

#[test]
fn dry_run_merge_reports_zero_removals() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let seed_path = dir.path().join("seed.json");
    let import_path = dir.path().join("import.json");

    seed_and_export(&db_path, &["a", "b"], &seed_path);

    let seed_content = std::fs::read_to_string(&seed_path).unwrap();
    let import_content = seed_content.replace("\"a\"", "\"c\"");
    std::fs::write(&import_path, import_content).unwrap();

    let result = dry_run_json(&db_path, &import_path, true);
    assert_eq!(result["dry_run"], true);
    assert_eq!(result["mode"], "merge");
    assert_eq!(result["concepts_before"], 2);
    assert_eq!(result["concepts_after"], 3, "a, b, c after merge");
    assert_eq!(result["new_concepts"], 1);
    assert_eq!(result["overlapping_concepts"], 1);
    assert_eq!(result["removed_concepts"], 0, "merge removes nothing");

    // Database unchanged.
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("get")
        .arg("a")
        .assert()
        .success();
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("get")
        .arg("c")
        .assert()
        .failure();
}

#[test]
fn dry_run_does_not_create_a_missing_database() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("nonexistent.db");
    let import_path = write_export_json(&dir, "import.json", &["x"], &[]);

    assert!(!db_path.exists(), "database must not exist before preview");

    let result = dry_run_json(&db_path, &import_path, false);
    assert_eq!(result["dry_run"], true);
    assert_eq!(
        result["concepts_before"], 0,
        "missing database previews as empty"
    );
    assert_eq!(result["new_concepts"], 1);

    assert!(
        !db_path.exists(),
        "dry-run must not create a database file at a previously absent path"
    );
}

#[test]
fn dry_run_invalid_payload_fails_and_preserves_state() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let seed_path = dir.path().join("seed.json");

    seed_and_export(&db_path, &["a"], &seed_path);

    // Write an invalid JSON file.
    let bad_path = dir.path().join("bad.json");
    std::fs::write(&bad_path, "not valid json {broken").unwrap();

    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("import")
        .arg(&bad_path)
        .arg("--dry-run")
        .assert()
        .failure();

    // State unchanged.
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("get")
        .arg("a")
        .assert()
        .success();
}

#[test]
fn dry_run_duplicate_ids_fail_and_preserve_state() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let seed_path = dir.path().join("seed.json");

    seed_and_export(&db_path, &["a"], &seed_path);

    // Build a payload with duplicate ids.
    let dup_path = write_export_json(&dir, "dup.json", &["x", "x"], &[]);

    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("import")
        .arg(&dup_path)
        .arg("--dry-run")
        .assert()
        .failure();

    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("get")
        .arg("a")
        .assert()
        .success();
}

#[test]
fn dry_run_binary_format() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let seed_json = dir.path().join("seed.json");
    let seed_bin = dir.path().join("seed.csmb");
    let import_bin = dir.path().join("import.csmb");

    // Seed A,B and export in both formats.
    for id in ["a", "b"] {
        csm()
            .arg("--database")
            .arg(&db_path)
            .arg("inject")
            .arg(id)
            .assert()
            .success();
    }
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("export")
        .arg("-o")
        .arg(&seed_json)
        .assert()
        .success();
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("export")
        .arg("-o")
        .arg(&seed_bin)
        .arg("--format")
        .arg("binary")
        .assert()
        .success();

    // Modify the JSON (a -> c), then use it as the import source for both formats.
    let seed_content = std::fs::read_to_string(&seed_json).unwrap();
    let import_content = seed_content.replace("\"a\"", "\"c\"");
    let import_json = dir.path().join("import.json");
    std::fs::write(&import_json, import_content).unwrap();

    // For binary, just preview the seed binary (a,b) against the live db (a,b):
    // everything overlaps, nothing new, nothing removed.
    let result = dry_run_json(&db_path, &seed_bin, false);
    assert_eq!(result["format"], "binary");
    assert_eq!(result["concepts_before"], 2);
    assert_eq!(result["concepts_after"], 2);
    assert_eq!(result["new_concepts"], 0);
    assert_eq!(result["overlapping_concepts"], 2);
    assert_eq!(result["removed_concepts"], 0);

    // Also verify the JSON import preview for comparison.
    let json_result = dry_run_json(&db_path, &import_json, false);
    assert_eq!(json_result["format"], "json");
    assert_eq!(json_result["new_concepts"], 1);
    assert_eq!(json_result["overlapping_concepts"], 1);
    assert_eq!(json_result["removed_concepts"], 1);

    let _ = import_bin; // unused path placeholder
}

#[test]
fn dry_run_second_namespace() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let seed_path = dir.path().join("seed.json");
    let import_path = dir.path().join("import.json");

    // Seed concept in the "other" namespace.
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("--namespace")
        .arg("other")
        .arg("inject")
        .arg("other-a")
        .assert()
        .success();
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("--namespace")
        .arg("other")
        .arg("export")
        .arg("-o")
        .arg(&seed_path)
        .assert()
        .success();

    // Build import payload with a different id.
    let seed_content = std::fs::read_to_string(&seed_path).unwrap();
    let import_content = seed_content.replace("other-a", "other-b");
    std::fs::write(&import_path, import_content).unwrap();

    let mut cmd = csm();
    let output = cmd
        .arg("--database")
        .arg(&db_path)
        .arg("--namespace")
        .arg("other")
        .arg("--output-format")
        .arg("json")
        .arg("import")
        .arg(&import_path)
        .arg("--dry-run")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let result: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(result["namespace"], "other");
    assert_eq!(result["concepts_before"], 1);
    assert_eq!(result["new_concepts"], 1);
    assert_eq!(result["overlapping_concepts"], 0);
    assert_eq!(
        result["removed_concepts"], 1,
        "other-a removed in replace mode"
    );

    // Verify state unchanged.
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("--namespace")
        .arg("other")
        .arg("get")
        .arg("other-a")
        .assert()
        .success();
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("--namespace")
        .arg("other")
        .arg("get")
        .arg("other-b")
        .assert()
        .failure();
}

#[test]
fn dry_run_table_output() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let import_path = write_export_json(&dir, "import.json", &["x"], &[]);

    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("import")
        .arg(&import_path)
        .arg("--dry-run")
        .assert()
        .success()
        .stderr(predicates::str::contains("dry run"));
}

#[test]
fn dry_run_quiet_output() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let import_path = write_export_json(&dir, "import.json", &["x"], &[]);

    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("--output-format")
        .arg("quiet")
        .arg("import")
        .arg(&import_path)
        .arg("--dry-run")
        .assert()
        .success()
        .stdout(predicates::str::is_empty());
}

#[test]
fn dry_run_merge_edge_to_live_endpoint() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");

    // Seed a live concept.
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("inject")
        .arg("live-target")
        .assert()
        .success();

    // Build a merge payload: new concept with an edge to the live endpoint.
    let import_path = write_export_json(
        &dir,
        "merge-edge.json",
        &["newcomer"],
        &[("newcomer", "live-target", 0.4)],
    );

    // Merge preview must succeed (the live endpoint resolves).
    let result = dry_run_json(&db_path, &import_path, true);
    assert_eq!(result["mode"], "merge");
    assert_eq!(result["new_concepts"], 1);
    assert_eq!(result["associations_after"], 1);

    // Replace preview must fail (the endpoint is not in the payload).
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("import")
        .arg(&import_path)
        .arg("--dry-run")
        .assert()
        .failure();

    // State unchanged.
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("get")
        .arg("live-target")
        .assert()
        .success();
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("get")
        .arg("newcomer")
        .assert()
        .failure();
}

#[test]
fn normal_import_unchanged_by_dry_run_flag_absence() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let import_path = write_export_json(&dir, "import.json", &["x", "y"], &[]);

    // Normal import (no --dry-run) must still mutate.
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("import")
        .arg(&import_path)
        .assert()
        .success();

    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("get")
        .arg("x")
        .assert()
        .success();
    csm()
        .arg("--database")
        .arg(&db_path)
        .arg("get")
        .arg("y")
        .assert()
        .success();
}
