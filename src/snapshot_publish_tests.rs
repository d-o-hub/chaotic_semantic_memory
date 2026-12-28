#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Unit cases for snapshot publication.
//!
//! `tests/**` cannot reach these paths — the mutation gate runs `--lib` only — and
//! a short write or a refused rename has to be *injected*: a healthy filesystem
//! does not fail on demand. The fault seam is `#[cfg(test)]`-only
//! (`super::faults`), keyed by the exact destination each case exports to, so the
//! cases here and in `framework_ops_import_tests` do not disturb each other while
//! they run in parallel.

use crate::snapshot_publish::{faults, publish_snapshot, publish_snapshot_with};
use std::sync::atomic::Ordering;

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

    let attempts_before = super::TEMPORARY_SEQUENCE.load(Ordering::Relaxed);
    let error = publish_snapshot(&target, PREVIOUS_SNAPSHOT.to_vec())
        .await
        .expect_err("a destination whose directory does not exist cannot be published");
    assert!(
        matches!(error, csm_core_lib::error::MemoryError::Io(ref failure)
            if failure.kind() == std::io::ErrorKind::NotFound),
        "unexpected error: {error:?}"
    );
    assert_eq!(
        super::TEMPORARY_SEQUENCE.load(Ordering::Relaxed) - attempts_before,
        1,
        "only a name collision is worth another candidate; any other create error is final"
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

/// The `fsync` of the directory has no observable effect, but the path it opens
/// does: a bare file name must resolve to the working directory, and a path with
/// a parent to that parent.
#[test]
fn the_flushed_directory_is_the_destination_parent_or_the_working_directory() {
    use crate::snapshot_publish::snapshot_directory;
    use std::path::Path;

    assert_eq!(
        snapshot_directory(Path::new("export.json")),
        Path::new("."),
        "a bare file name is published in the working directory"
    );
    assert_eq!(
        snapshot_directory(Path::new("/srv/snapshots/export.json")),
        Path::new("/srv/snapshots"),
        "an absolute destination is published next to itself"
    );
}

/// A collision on the temporary name makes another candidate, it does not fail
/// the export — the mutant that treats every create error as a collision, or
/// every collision as fatal, is invisible without this double.
struct CollidesThenSucceeds {
    attempts: std::sync::atomic::AtomicUsize,
}

impl super::SnapshotIo for CollidesThenSucceeds {
    fn create_exclusive(&self, path: &std::path::Path) -> std::io::Result<std::fs::File> {
        if self.attempts.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "injected name collision",
            ));
        }
        super::SystemIo.create_exclusive(path)
    }

    fn stage_payload(&self, file: &mut std::fs::File, data: &[u8]) -> std::io::Result<()> {
        super::SystemIo.stage_payload(file, data)
    }

    fn replace(&self, source: &std::path::Path, target: &std::path::Path) -> std::io::Result<()> {
        super::SystemIo.replace(source, target)
    }

    fn remove(&self, path: &std::path::Path) -> std::io::Result<()> {
        super::SystemIo.remove(path)
    }
}

#[test]
fn a_taken_temporary_name_is_retried_instead_of_failing_the_export() {
    let directory = tempfile::tempdir().unwrap();
    let target = destination(directory.path(), "export.json");
    let io = CollidesThenSucceeds {
        attempts: std::sync::atomic::AtomicUsize::new(0),
    };

    publish_snapshot_with(&io, &target, PREVIOUS_SNAPSHOT)
        .expect("one collision must be retried, not reported");

    assert_eq!(
        io.attempts.load(Ordering::SeqCst),
        2,
        "publication must try a second candidate after the collision"
    );
    assert_eq!(std::fs::read(&target).unwrap(), PREVIOUS_SNAPSHOT);
    assert_eq!(entries(directory.path()), vec!["export.json".to_string()]);
}

/// Every candidate taken: the retry budget is spent and the collision is
/// reported, rather than looping forever or retrying fewer than the budget.
struct NeverSucceeds {
    attempts: std::sync::atomic::AtomicUsize,
}

impl super::SnapshotIo for NeverSucceeds {
    fn create_exclusive(&self, _path: &std::path::Path) -> std::io::Result<std::fs::File> {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "injected name collision",
        ))
    }

    fn stage_payload(&self, file: &mut std::fs::File, data: &[u8]) -> std::io::Result<()> {
        super::SystemIo.stage_payload(file, data)
    }

    fn replace(&self, source: &std::path::Path, target: &std::path::Path) -> std::io::Result<()> {
        super::SystemIo.replace(source, target)
    }

    fn remove(&self, path: &std::path::Path) -> std::io::Result<()> {
        super::SystemIo.remove(path)
    }
}

#[test]
fn an_exhausted_retry_budget_reports_the_collision() {
    let directory = tempfile::tempdir().unwrap();
    let target = destination(directory.path(), "export.json");
    let io = NeverSucceeds {
        attempts: std::sync::atomic::AtomicUsize::new(0),
    };

    let error = publish_snapshot_with(&io, &target, PREVIOUS_SNAPSHOT)
        .expect_err("no free temporary name must fail the export");

    assert!(
        matches!(error, csm_core_lib::error::MemoryError::Io(ref failure)
            if failure.kind() == std::io::ErrorKind::AlreadyExists),
        "unexpected error: {error:?}"
    );
    assert_eq!(
        io.attempts.load(Ordering::SeqCst),
        super::MAX_CREATE_ATTEMPTS as usize,
        "the budget is the documented number of candidates"
    );
    assert_eq!(
        entries(directory.path()),
        Vec::<String>::new(),
        "a publication that never got a file leaves nothing behind"
    );
}
