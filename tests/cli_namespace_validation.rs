//! #1147: an invalid `--namespace` must fail the command instead of silently
//! acting on the builder's previous selection (`_default`).
//!
//! Before the fix `csm delete --force --namespace <129 bytes> victim` exited 0
//! and removed `victim` from `_default`: the builder warned and kept the old
//! namespace, so a delete aimed at one namespace destroyed a record in another.
//! These cases exercise the shared CLI funnel for a write (`delete`), a read
//! (`get`) and a second write (`inject`).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use assert_cmd::Command;
use assert_cmd::cargo::cargo_bin_cmd;
use predicates::prelude::*;
use std::path::Path;

fn csm() -> Command {
    let mut cmd = cargo_bin_cmd!("csm");
    cmd.current_dir(std::env::current_dir().expect("should have current dir"));
    cmd
}

/// Seed one record in `_default` and prove it is readable before each case, so
/// a later "still there" assertion cannot pass on an empty database.
fn seed(db: &Path, id: &str) {
    csm()
        .arg("--database")
        .arg(db)
        .arg("inject")
        .arg(id)
        .assert()
        .success();
    let body = csm()
        .arg("--database")
        .arg(db)
        .arg("get")
        .arg(id)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(
        !body.is_empty(),
        "positive control: {id} must be readable in _default before the refused command"
    );
}

fn assert_rejected(db: &Path, command: &[&str], namespace: &str) {
    csm()
        .arg("--database")
        .arg(db)
        .args(command)
        .arg("--namespace")
        .arg(namespace)
        .assert()
        .code(5)
        .stderr(predicate::str::contains("invalid namespace"));
}

#[test]
fn delete_with_overlong_namespace_refuses_and_keeps_the_default_record() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = dir.path().join("csm.db");
    seed(&db, "victim");

    // 129 bytes: one past the documented namespace maximum.
    assert_rejected(&db, &["delete", "--force", "victim"], &"a".repeat(129));

    csm()
        .arg("--database")
        .arg(&db)
        .arg("get")
        .arg("victim")
        .assert()
        .success();
}

#[test]
fn delete_with_empty_namespace_refuses_and_keeps_the_default_record() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = dir.path().join("csm.db");
    seed(&db, "victim");

    assert_rejected(&db, &["delete", "--force", "victim"], "");

    csm()
        .arg("--database")
        .arg(&db)
        .arg("get")
        .arg("victim")
        .assert()
        .success();
}

#[test]
fn delete_with_control_character_namespace_refuses() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = dir.path().join("csm.db");
    seed(&db, "victim");

    assert_rejected(&db, &["delete", "--force", "victim"], "bad\nns");

    csm()
        .arg("--database")
        .arg(&db)
        .arg("get")
        .arg("victim")
        .assert()
        .success();
}

#[test]
fn read_with_overlong_namespace_refuses_instead_of_reading_default() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = dir.path().join("csm.db");
    seed(&db, "victim");

    // An over-long namespace must not silently read `_default` either.
    assert_rejected(&db, &["get", "victim"], &"a".repeat(129));
}

#[test]
fn write_with_overlong_namespace_refuses() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = dir.path().join("csm.db");

    assert_rejected(&db, &["inject", "fresh"], &"a".repeat(129));

    // Nothing was written under the fallback namespace.
    csm()
        .arg("--database")
        .arg(&db)
        .arg("get")
        .arg("fresh")
        .assert()
        .failure();
}

#[test]
fn a_namespace_at_the_byte_boundary_still_works() {
    let dir = tempfile::tempdir().expect("temp dir");
    let db = dir.path().join("csm.db");
    let ns = "a".repeat(128);

    csm()
        .arg("--database")
        .arg(&db)
        .arg("inject")
        .arg("boundary")
        .arg("--namespace")
        .arg(&ns)
        .assert()
        .success();

    csm()
        .arg("--database")
        .arg(&db)
        .arg("get")
        .arg("boundary")
        .arg("--namespace")
        .arg(&ns)
        .assert()
        .success();

    // The same id is absent from `_default`: the write really landed in `ns`.
    csm()
        .arg("--database")
        .arg(&db)
        .arg("get")
        .arg("boundary")
        .assert()
        .failure();
}
