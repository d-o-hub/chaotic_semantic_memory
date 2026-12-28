//! Crash-safe publication of export snapshots (issue #1201).
//!
//! `export_json` and `export_binary` serialize the whole payload before they reach
//! the filesystem, so serialization cannot damage a destination; the write could.
//! `fs::write` truncates the validated path and then streams the bytes, so a
//! disk-full, a short write or a killed process left a truncated file where the
//! last good snapshot used to be — the CLI reported an export error while the
//! previous snapshot was already gone.
//!
//! Publication never writes the destination. It creates a unique sibling
//! exclusively, writes every byte into it, syncs it, closes it, and renames it
//! onto the destination inside the same directory, which replaces the destination
//! in one step on Unix and on Windows (`MoveFileExW` with
//! `MOVEFILE_REPLACE_EXISTING`). A failure removes only the temporary file this
//! call created; the previous snapshot is never deleted as a fallback.
//!
//! # What the guarantee covers
//!
//! * **Process interruption** — panic, `SIGKILL`, a closed terminal, a full disk
//!   or a failed rename: the destination still holds the previous snapshot, on
//!   every platform. This is the guarantee the tests assert.
//! * **Power loss** — the payload is `fsync`ed before the rename, and on Unix the
//!   parent directory is `fsync`ed after it, so the new snapshot survives a power
//!   cut there. Windows has no portable directory flush, so after a power cut the
//!   destination may still show the *previous* snapshot; it is never a torn one.
//! * **Concurrent exports to one destination** — each writer renames its own
//!   temporary file, so the last rename wins and a reader always decodes one
//!   complete payload from one writer.
//!
//! Overwrite-on-success is unchanged: a successful export replaces whatever the
//! destination held, and the payload formats are untouched. Two details follow
//! from replacing by rename rather than by write. The destination's *own*
//! permissions no longer decide an export (replacing is a directory operation),
//! and a destination that is a symlink is replaced by the snapshot instead of
//! being written through.

use std::fs::{File, OpenOptions};
use std::io::{Error, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use csm_core_lib::error::{MemoryError, Result};

/// Suffix of the sibling temporary file. The whole name starts with a dot so an
/// interrupted export leaves it hidden next to the snapshot it did not replace.
const TEMPORARY_SUFFIX: &str = ".tmp";
/// A name collision means another writer holds that candidate; the pid, clock and
/// sequence already make one unlikely, so exhausting this is a real anomaly.
const MAX_CREATE_ATTEMPTS: u32 = 16;

static TEMPORARY_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// The filesystem operations publication needs, separated so the failure paths
/// can be exercised without a full disk or an unrenameable directory.
pub(crate) trait SnapshotIo {
    fn create_exclusive(&self, path: &Path) -> std::io::Result<File>;
    /// Write every byte and push them to stable storage before this returns.
    ///
    /// Write and sync are one operation on purpose: a separate `sync` hook had no
    /// observable effect, so the mutation gate could delete its body and every
    /// test still passed. Fused with the write, an empty body loses the payload
    /// and the export tests fail.
    fn stage_payload(&self, file: &mut File, data: &[u8]) -> std::io::Result<()>;
    fn replace(&self, source: &Path, target: &Path) -> std::io::Result<()>;
    fn remove(&self, path: &Path) -> std::io::Result<()>;
}

/// The real filesystem.
pub(crate) struct SystemIo;

impl SnapshotIo for SystemIo {
    fn create_exclusive(&self, path: &Path) -> std::io::Result<File> {
        OpenOptions::new().write(true).create_new(true).open(path)
    }

    fn stage_payload(&self, file: &mut File, data: &[u8]) -> std::io::Result<()> {
        file.write_all(data)?;
        file.flush()?;
        file.sync_all()
    }

    fn replace(&self, source: &Path, target: &Path) -> std::io::Result<()> {
        std::fs::rename(source, target)
    }

    fn remove(&self, path: &Path) -> std::io::Result<()> {
        std::fs::remove_file(path)
    }
}

/// Publish `data` at `target`, replacing the destination only once every byte is
/// safely on disk.
pub(crate) async fn publish_snapshot(target: &Path, data: Vec<u8>) -> Result<()> {
    let target = target.to_path_buf();
    let outcome = tokio::task::spawn_blocking(move || {
        let io = publication_io(&target);
        publish_snapshot_with(&io, &target, &data)
    })
    .await;

    match outcome {
        Ok(result) => result,
        Err(error) => Err(MemoryError::Io(Error::other(format!(
            "snapshot publication did not complete: {error}"
        )))),
    }
}

#[cfg(not(test))]
fn publication_io(_target: &Path) -> impl SnapshotIo {
    SystemIo
}

#[cfg(test)]
fn publication_io(target: &Path) -> impl SnapshotIo {
    faults::io_for(target)
}

/// The synchronous body of [`publish_snapshot`], shared by both export formats.
pub(crate) fn publish_snapshot_with<S: SnapshotIo>(
    io: &S,
    target: &Path,
    data: &[u8],
) -> Result<()> {
    let (temporary, mut file) = create_temporary(io, target)?;
    let staged = io.stage_payload(&mut file, data);
    // The handle has to be closed before the rename: Windows refuses to replace
    // a file that is still open.
    drop(file);

    if let Err(error) = staged {
        discard(io, &temporary);
        return Err(MemoryError::Io(error));
    }

    if let Err(error) = io.replace(&temporary, target) {
        discard(io, &temporary);
        return Err(MemoryError::Io(error));
    }

    flush_directory(target);
    Ok(())
}

fn create_temporary<S: SnapshotIo>(io: &S, target: &Path) -> Result<(PathBuf, File)> {
    let mut collision = None;
    for _attempt in 0..MAX_CREATE_ATTEMPTS {
        let candidate = unique_sibling(target);
        match io.create_exclusive(&candidate) {
            Ok(file) => return Ok((candidate, file)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => collision = Some(error),
            Err(error) => return Err(MemoryError::Io(error)),
        }
    }

    Err(MemoryError::Io(collision.unwrap_or_else(|| {
        Error::new(
            ErrorKind::AlreadyExists,
            "no unique snapshot temporary name was available",
        )
    })))
}

fn unique_sibling(target: &Path) -> PathBuf {
    let sequence = TEMPORARY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let name = target.file_name().map_or_else(
        || "snapshot".to_string(),
        |name| name.to_string_lossy().to_string(),
    );

    target.with_file_name(format!(
        ".{name}.{}.{nanos}.{sequence}{TEMPORARY_SUFFIX}",
        std::process::id()
    ))
}

/// Remove the temporary file this call owns. A failure here leaks one hidden
/// sibling and is reported, but it never touches the destination.
fn discard<S: SnapshotIo>(io: &S, temporary: &Path) {
    if let Err(error) = io.remove(temporary) {
        tracing::warn!(
            path = %temporary.display(),
            %error,
            "could not remove the abandoned snapshot temporary file"
        );
    }
}

/// Flush the directory entry the rename created, so the new snapshot survives a
/// power cut rather than only a killed process.
///
/// Miri supports `fsync` for file-backed descriptors alone, so it aborts on the
/// directory handle (`unsupported operation: fsync is only supported on
/// file-backed file descriptors`, run 52343799898). The durability of a rename is
/// not something an interpreter can model anyway, so the interpreter gets the
/// same no-op Windows does; the file's own `sync_all` still runs under Miri.
/// The directory holding the destination, or the working directory for a bare
/// file name. Extracted from the flush itself so a test can see the choice: the
/// `fsync` has no observable effect, the path it opens does.
fn snapshot_directory(target: &Path) -> &Path {
    target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

#[cfg(all(unix, not(miri)))]
fn flush_directory(target: &Path) {
    let directory = snapshot_directory(target);

    if let Err(error) = File::open(directory).and_then(|handle| handle.sync_all()) {
        tracing::warn!(
            path = %directory.display(),
            %error,
            "the snapshot rename was not flushed to the directory entry"
        );
    }
}

#[cfg(not(all(unix, not(miri))))]
fn flush_directory(_target: &Path) {}

/// Test-only failure injection.
///
/// A healthy filesystem cannot produce a short write or a refused rename on
/// demand, and the guarantee under test is exactly what happens on those paths, so
/// a test arms a fault against the one destination it exports to and publication
/// takes it once. The fault is keyed by the full destination path, so the other
/// tests that export while this one runs are untouched; it is `#[cfg(test)]`-only
/// and therefore absent from every shipped build.
#[cfg(test)]
pub(crate) mod faults {
    use std::fs::File;
    use std::io::{Error, ErrorKind, Write};
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, MutexGuard};

    use super::{SnapshotIo, SystemIo};

    /// The prefix a short write commits before the injected error.
    pub(crate) const SHORT_WRITE_BYTES: usize = 16;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) enum Fault {
        /// Write part of the payload, then fail as a full disk would.
        ShortWrite,
        /// Fail the rename that publishes the temporary file.
        ReplaceFailure,
    }

    /// One entry per armed destination: the cases run in parallel, so a single
    /// slot would let the later `arm` overwrite the earlier one and leave that
    /// export unfaulted, which is a flake rather than a passing assertion.
    static ARMED: Mutex<Vec<(PathBuf, Fault)>> = Mutex::new(Vec::new());

    /// Disarms the fault when the test that armed it leaves.
    pub(crate) struct Armed(PathBuf);

    impl Drop for Armed {
        fn drop(&mut self) {
            armed().retain(|(path, _)| path != &self.0);
        }
    }

    fn armed() -> MutexGuard<'static, Vec<(PathBuf, Fault)>> {
        ARMED
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Arm `fault` for the export to `target`.
    pub(crate) fn arm(target: &Path, fault: Fault) -> Armed {
        armed().push((target.to_path_buf(), fault));
        Armed(target.to_path_buf())
    }

    fn take(target: &Path) -> Option<Fault> {
        let mut armed = armed();
        let position = armed.iter().position(|(path, _)| path == target)?;
        Some(armed.swap_remove(position).1)
    }

    pub(crate) struct FaultyIo(Option<Fault>);

    /// The filesystem publication uses under `cfg(test)`, faulty for one target
    /// when a test armed it.
    pub(crate) fn io_for(target: &Path) -> FaultyIo {
        FaultyIo(take(target))
    }

    impl SnapshotIo for FaultyIo {
        fn create_exclusive(&self, path: &Path) -> std::io::Result<File> {
            SystemIo.create_exclusive(path)
        }

        fn stage_payload(&self, file: &mut File, data: &[u8]) -> std::io::Result<()> {
            if self.0 != Some(Fault::ShortWrite) {
                return SystemIo.stage_payload(file, data);
            }
            let committed = SHORT_WRITE_BYTES.min(data.len());
            file.write_all(&data[..committed])?;
            Err(Error::new(ErrorKind::StorageFull, "injected short write"))
        }

        fn replace(&self, source: &Path, target: &Path) -> std::io::Result<()> {
            if self.0 == Some(Fault::ReplaceFailure) {
                return Err(Error::new(
                    ErrorKind::PermissionDenied,
                    "injected replacement failure",
                ));
            }
            SystemIo.replace(source, target)
        }

        fn remove(&self, path: &Path) -> std::io::Result<()> {
            SystemIo.remove(path)
        }
    }
}

#[cfg(test)]
#[path = "snapshot_publish_tests.rs"]
mod snapshot_publish_tests;
