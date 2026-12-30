#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! #1204: `csm export` and `csm import` must print exactly **one** JSON object
//! for `--output-format json`, so the whole of stdout is a single JSON text
//! (RFC 8259) and `serde_json::from_slice(&stdout)` succeeds. Before the fix a
//! successful run printed a `{"status":"success"}` object, a payload object and
//! — for an empty export or a replacing import — a `{"status":"warning"}`
//! object, so a consumer that parses all of stdout hit trailing data at line 2.
//!
//! Every case runs the real binary against a disposable database in its own
//! temporary directory, and every JSON case parses the *entire* stdout rather
//! than selecting a line, which is what makes a second object a failure.
//!
//! Run with: `cargo test --test cli_export_import_json --features cli`

#![cfg(feature = "cli")]

use assert_cmd::Command;
use assert_cmd::cargo::cargo_bin_cmd;
use predicates::prelude::*;
use serde_json::Value;
use std::path::Path;
use tempfile::TempDir;

const EMPTY_EXPORT_WARNING: &str = "exporting empty memory state";
const REPLACE_IMPORT_WARNING: &str = "existing state cleared before import";

fn csm(dir: &Path) -> Command {
    let mut cmd = cargo_bin_cmd!("csm");
    cmd.current_dir(dir);
    cmd
}

/// Parse all of stdout as one JSON text. `serde_json::from_slice` refuses
/// trailing data, so a second object fails here instead of being ignored.
fn single_json_object(stdout: &[u8]) -> Value {
    serde_json::from_slice(stdout).unwrap_or_else(|e| {
        panic!(
            "stdout must be exactly one JSON object (#1204), got {e}: {:?}",
            String::from_utf8_lossy(stdout)
        )
    })
}

fn run_json(dir: &Path, database: &str, command: &[&str]) -> Value {
    let output = csm(dir)
        .arg("--database")
        .arg(database)
        .arg("--output-format")
        .arg("json")
        .args(command)
        .output()
        .expect("csm should run");
    assert!(
        output.status.success(),
        "command {command:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    single_json_object(&output.stdout)
}

fn seed(dir: &Path, database: &str, ids: &[&str]) {
    for id in ids {
        csm(dir)
            .arg("--database")
            .arg(database)
            .arg("inject")
            .arg(id)
            .assert()
            .success();
    }
}

fn concept_count(dir: &Path, database: &str) -> u64 {
    let stats = run_json(dir, database, &["stats"]);
    stats["concept_count"].as_u64().expect("concept_count")
}

#[test]
fn empty_export_prints_one_object_carrying_the_empty_warning() {
    let dir = TempDir::new().expect("tempdir");

    let value = run_json(dir.path(), "empty.db", &["export", "-o", "empty.json"]);

    assert_eq!(value["status"], "success");
    assert_eq!(value["message"], "exported 0 concepts to empty.json");
    assert_eq!(value["exported"], 0);
    assert_eq!(value["path"], "empty.json");
    assert_eq!(
        value["warnings"],
        serde_json::json!([EMPTY_EXPORT_WARNING]),
        "the empty-state warning must travel inside the result object"
    );
    assert!(
        dir.path().join("empty.json").exists(),
        "the snapshot itself must still be written"
    );
}

#[test]
fn populated_export_prints_one_object_without_warnings() {
    let dir = TempDir::new().expect("tempdir");
    seed(dir.path(), "memory.db", &["alpha", "beta"]);

    let value = run_json(dir.path(), "memory.db", &["export", "-o", "snapshot.json"]);

    assert_eq!(value["status"], "success");
    assert_eq!(value["message"], "exported 2 concepts to snapshot.json");
    assert_eq!(value["exported"], 2);
    assert_eq!(value["path"], "snapshot.json");
    assert_eq!(
        value["warnings"],
        serde_json::json!([]),
        "a populated export raises no warning and the key stays present"
    );
}

#[test]
fn binary_export_prints_one_object_and_produces_an_importable_snapshot() {
    let dir = TempDir::new().expect("tempdir");
    seed(dir.path(), "memory.db", &["alpha", "beta"]);

    let value = run_json(
        dir.path(),
        "memory.db",
        &["export", "-o", "snapshot.bin", "--format", "binary"],
    );

    assert_eq!(value["exported"], 2);
    assert_eq!(value["path"], "snapshot.bin");
    assert_eq!(value["warnings"], serde_json::json!([]));

    let bytes = std::fs::read(dir.path().join("snapshot.bin")).expect("read snapshot");
    assert!(
        !bytes.starts_with(b"{"),
        "a --format binary snapshot must not be a JSON document"
    );

    let imported = run_json(dir.path(), "restored.db", &["import", "snapshot.bin"]);
    assert_eq!(imported["imported"], 2);
    assert_eq!(concept_count(dir.path(), "restored.db"), 2);
}

#[test]
fn merge_import_prints_one_object_with_merge_true_and_no_warning() {
    let dir = TempDir::new().expect("tempdir");
    seed(dir.path(), "source.db", &["alpha", "beta"]);
    run_json(dir.path(), "source.db", &["export", "-o", "snapshot.json"]);
    seed(dir.path(), "target.db", &["gamma"]);

    let value = run_json(
        dir.path(),
        "target.db",
        &["import", "snapshot.json", "--merge"],
    );

    assert_eq!(value["status"], "success");
    assert_eq!(value["message"], "imported 2 concepts from snapshot.json");
    assert_eq!(value["imported"], 2);
    assert_eq!(value["path"], "snapshot.json");
    assert_eq!(value["merge"], true);
    assert_eq!(
        value["warnings"],
        serde_json::json!([]),
        "a merging import clears nothing and must not warn"
    );
    assert_eq!(concept_count(dir.path(), "target.db"), 3);
}

#[test]
fn replace_import_prints_one_object_carrying_the_cleared_state_warning() {
    let dir = TempDir::new().expect("tempdir");
    seed(dir.path(), "source.db", &["alpha", "beta"]);
    run_json(dir.path(), "source.db", &["export", "-o", "snapshot.json"]);
    seed(dir.path(), "target.db", &["gamma"]);

    let value = run_json(dir.path(), "target.db", &["import", "snapshot.json"]);

    assert_eq!(value["status"], "success");
    assert_eq!(value["imported"], 2);
    assert_eq!(value["merge"], false);
    assert_eq!(
        value["warnings"],
        serde_json::json!([REPLACE_IMPORT_WARNING]),
        "the cleared-state warning must travel inside the result object"
    );
    assert_eq!(
        concept_count(dir.path(), "target.db"),
        2,
        "a replacing import drops the prior concept instead of accumulating"
    );
}

#[test]
fn table_output_keeps_stdout_empty_and_reports_on_stderr() {
    let dir = TempDir::new().expect("tempdir");
    seed(dir.path(), "memory.db", &["alpha"]);

    csm(dir.path())
        .arg("--database")
        .arg("memory.db")
        .args(["export", "-o", "table.json"])
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains(
            "exported 1 concepts to table.json",
        ));

    csm(dir.path())
        .arg("--database")
        .arg("empty.db")
        .args(["export", "-o", "empty.json"])
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains(EMPTY_EXPORT_WARNING));

    csm(dir.path())
        .arg("--database")
        .arg("memory.db")
        .args(["import", "table.json"])
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains(REPLACE_IMPORT_WARNING));
}

#[test]
fn quiet_output_prints_nothing_for_export_and_import() {
    let dir = TempDir::new().expect("tempdir");
    seed(dir.path(), "memory.db", &["alpha"]);

    csm(dir.path())
        .arg("--database")
        .arg("memory.db")
        .arg("--output-format")
        .arg("quiet")
        .args(["export", "-o", "quiet.json"])
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::is_empty());

    csm(dir.path())
        .arg("--database")
        .arg("memory.db")
        .arg("--output-format")
        .arg("quiet")
        .args(["import", "quiet.json"])
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::is_empty());
}

#[test]
fn failed_import_keeps_stdout_empty_and_exits_with_the_input_code() {
    let dir = TempDir::new().expect("tempdir");

    csm(dir.path())
        .arg("--database")
        .arg("memory.db")
        .arg("--output-format")
        .arg("json")
        .args(["import", "missing.json"])
        .assert()
        .code(3)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("import file does not exist"));
}
