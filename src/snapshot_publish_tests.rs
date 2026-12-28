#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Unit cases for snapshot publication.
//!
//! `tests/**` cannot reach these paths — the mutation gate runs `--lib` only — and
//! a short write or a refused rename has to be *injected*: a healthy filesystem
//! does not fail on demand. The fault seam is `#[cfg(test)]`-only
//! (`super::faults`), keyed by the exact destination each case exports to, so the
//! cases here and in `framework_ops_import_tests` do not disturb each other while
//! they run in parallel.

use crate::snapshot_publish::{faults, publish_snapshot};

const PREVIOUS_SNAPSHOT: &[u8] = b"{\"concepts\":[\"previous snapshot that must survive\"]}";
const REPLACEMENT_SNAPSHOT: &[u8] = b"{\"concepts\":[\"replacement snapshot that must not land\"]}";

/// The canonical destination, because publication compares the path it is handed
/// and the fault is armed with the same spelling.
fn destination(directory: &std::path::Path, name: &str) -> std::path::PathBuf {
    let target = directory.canonicalize().unwrap().join(name);
    target.canonicalize().unwrap_or(target)
}

fn entries(directory: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

async fn publish(directory: &std::path::Path, name: &str, data: &[u8]) {
    let target = destination(directory, name);
    publish_snapshot(&target, data.to_vec()).await.unwrap();
}

#[tokio::test]
async fn a_short_write_keeps_the_previous_snapshot_and_leaves_no_temporary() {
    let directory = tempfile::tempdir().unwrap();
    let target = destination(directory.path(), "export.json");
    std::fs::write(&target, PREVIOUS_SNAPSHOT).unwrap();

    let _armed = faults::arm(&target, faults::Fault::ShortWrite);
    let error = publish_snapshot(&target, REPLACEMENT_SNAPSHOT.to_vec())
        .await
        .expect_err("a short write must report the export as failed");

    assert!(
        matches!(error, csm_core_lib::error::MemoryError::Io(ref failure)
            if failure.kind() == std::io::ErrorKind::StorageFull),
        "unexpected error: {error:?}"
    );
    assert_eq!(
        std::fs::read(&target).unwrap(),
        PREVIOUS_SNAPSHOT,
        "the destination must still hold the last complete snapshot"
    );
    assert_eq!(
        entries(directory.path()),
        vec!["export.json".to_string()],
        "the abandoned temporary file must not outlive the handled error"
    );
}

#[tokio::test]
async fn a_refused_replacement_keeps_the_previous_snapshot_and_leaves_no_temporary() {
    let directory = tempfile::tempdir().unwrap();
    let target = destination(directory.path(), "export.csmb");
    std::fs::write(&target, PREVIOUS_SNAPSHOT).unwrap();

    let _armed = faults::arm(&target, faults::Fault::ReplaceFailure);
    let error = publish_snapshot(&target, REPLACEMENT_SNAPSHOT.to_vec())
        .await
        .expect_err("a refused rename must report the export as failed");

    assert!(
        matches!(error, csm_core_lib::error::MemoryError::Io(_)),
        "unexpected error: {error:?}"
    );
    assert_eq!(
        std::fs::read(&target).unwrap(),
        PREVIOUS_SNAPSHOT,
        "a failed publication must never delete or truncate the previous snapshot"
    );
    assert_eq!(
        entries(directory.path()),
        vec!["export.csmb".to_string()],
        "the temporary file the failed rename owned must be gone"
    );
}

#[tokio::test]
async fn a_successful_publication_replaces_the_previous_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    publish(directory.path(), "export.json", PREVIOUS_SNAPSHOT).await;
    publish(directory.path(), "export.json", REPLACEMENT_SNAPSHOT).await;

    assert_eq!(
        std::fs::read(destination(directory.path(), "export.json")).unwrap(),
        REPLACEMENT_SNAPSHOT,
        "overwrite-on-success is unchanged: the newer complete snapshot wins"
    );
    assert_eq!(
        entries(directory.path()),
        vec!["export.json".to_string()],
        "the rename must not leave its temporary file behind"
    );
}

#[tokio::test]
async fn an_abandoned_temporary_file_is_never_deleted() {
    let directory = tempfile::tempdir().unwrap();
    let abandoned = directory.path().join(".export.json.4242.1.0.tmp");
    std::fs::write(&abandoned, b"not ours").unwrap();

    publish(directory.path(), "export.json", PREVIOUS_SNAPSHOT).await;

    assert!(
        abandoned.exists(),
        "cleanup may remove only the temporary file this call created"
    );
    assert_eq!(
        entries(directory.path()).len(),
        2,
        "the publication adds its snapshot and nothing else"
    );
}

#[tokio::test]
async fn a_missing_parent_directory_is_reported_without_a_temporary() {
    let directory = tempfile::tempdir().unwrap();
    let target = directory
        .path()
        .canonicalize()
        .unwrap()
        .join("absent/export.json");

    let error = publish_snapshot(&target, PREVIOUS_SNAPSHOT.to_vec())
        .await
        .expect_err("a destination whose directory does not exist cannot be published");
    assert!(
        matches!(error, csm_core_lib::error::MemoryError::Io(_)),
        "unexpected error: {error:?}"
    );
    assert!(
        !directory.path().join("absent").exists(),
        "publication must not create the destination's directory"
    );
}

/// Excluded from Miri: it needs a multi-threaded runtime and real file renames,
/// and rename atomicity is a property of the kernel, not of an interpreter.
#[cfg(not(miri))]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_publications_leave_one_complete_payload() {
    let directory = tempfile::tempdir().unwrap();
    let target = destination(directory.path(), "export.json");
    std::fs::write(&target, PREVIOUS_SNAPSHOT).unwrap();

    let payloads: Vec<Vec<u8>> = (0..8u8)
        .map(|writer| {
            let mut payload = format!("{{\"writer\":{writer},\"body\":\"").into_bytes();
            payload.extend(std::iter::repeat_n(b'x', 64 * 1024));
            payload.extend_from_slice(b"\"}");
            payload
        })
        .collect();

    let mut tasks = Vec::new();
    for payload in &payloads {
        let target = target.clone();
        let payload = payload.clone();
        tasks.push(tokio::spawn(async move {
            publish_snapshot(&target, payload).await
        }));
    }
    for task in tasks {
        task.await.unwrap().unwrap();
    }

    let published = std::fs::read(&target).unwrap();
    assert!(
        payloads.contains(&published),
        "the destination must decode as exactly one writer's complete payload, got {} bytes",
        published.len()
    );
    assert_eq!(
        entries(directory.path()),
        vec!["export.json".to_string()],
        "every writer cleans up its own temporary file"
    );
}
