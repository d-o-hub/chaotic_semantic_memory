//! Ownership rules for `index-dir --sync`.
//!
//! Extracted from `index_dir` to satisfy the 500 LOC gate. A synchronization may
//! only retire records this tool produced for the run's own scope (#1158).

use crate::singularity::Concept;
use std::collections::HashSet;

/// Metadata key naming the tool that produced a concept.
pub const PRODUCER_KEY: &str = "producer";

/// [`PRODUCER_KEY`] value written by `index-dir` on every chunk it owns.
pub const PRODUCER_INDEX_DIR: &str = "index-dir";

/// Source path recorded on a concept, falling back to the legacy `path` key.
pub(crate) fn concept_source(concept: &Concept) -> Option<&str> {
    concept
        .metadata
        .get("source")
        .and_then(|value| value.as_str())
        .or_else(|| {
            concept
                .metadata
                .get("path")
                .and_then(|value| value.as_str())
        })
}

/// Source path embedded in a generated `md:<path>:<level>:<index>` chunk id.
///
/// The path may itself contain `:`, so the level and index are peeled off from
/// the right; anything that does not parse as that shape is not a managed id.
pub(crate) fn legacy_chunk_path(id: &str) -> Option<&str> {
    let rest = id.strip_prefix("md:")?;
    let (head, index) = rest.rsplit_once(':')?;
    let (path, level) = head.rsplit_once(':')?;
    index.parse::<usize>().ok()?;
    level.parse::<usize>().ok()?;
    if path.is_empty() { None } else { Some(path) }
}

/// Whether `index-dir` produced `concept` for `declared_scope`.
///
/// Ownership is evidence, not a side effect of carrying a `source`: a record has
/// to be stamped with [`PRODUCER_INDEX_DIR`], or be a legacy generated chunk id
/// whose own `source`/`path` metadata names the path baked into that id. A
/// `scope` that is present and different is an explicit claim on another run's
/// records and vetoes deletion, so a glob cannot widen the run's scope (#1158).
pub fn is_owned_chunk(concept: &Concept, declared_scope: &str) -> bool {
    if concept
        .metadata
        .get("scope")
        .and_then(|value| value.as_str())
        .is_some_and(|scope| scope != declared_scope)
    {
        return false;
    }
    if concept
        .metadata
        .get(PRODUCER_KEY)
        .and_then(|value| value.as_str())
        == Some(PRODUCER_INDEX_DIR)
    {
        return true;
    }
    legacy_chunk_path(&concept.id).is_some_and(|path| concept_source(concept) == Some(path))
}

/// Whether an owned chunk is obsolete for this run.
///
/// A chunk of a file this run indexed is obsolete once the file no longer holds
/// it. A chunk whose file the run did not index (deleted, or no longer matched)
/// is obsolete only when one of the run's globs still claims that path.
pub(crate) fn is_obsolete_chunk(
    concept_id: &str,
    source: Option<&str>,
    active_sources: &HashSet<String>,
    new_chunk_ids: &HashSet<String>,
    glob_matchers: &[glob::Pattern],
) -> bool {
    let Some(source) = source else {
        return false;
    };
    if active_sources.contains(source) {
        return !new_chunk_ids.contains(concept_id);
    }
    glob_matchers.iter().any(|pattern| pattern.matches(source))
}

#[cfg(test)]
#[path = "index_dir_ownership_tests.rs"]
mod index_dir_ownership_tests;
