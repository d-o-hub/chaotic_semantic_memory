//! Shared namespace loading: staged construction and publication.
//!
//! Every path that turns durable rows into in-memory state — a direct open
//! (`load_replace`), a lazy load (`ensure_namespace_loaded`) and a reconciliation
//! (`reload_namespace_from_rows`) — goes through this module, so all three
//! validate the same rows and publish a complete candidate or nothing at all
//! (#1149).

use crate::framework::ChaoticSemanticFramework;
use crate::index_envelope::IndexSnapshotEnvelope;
use crate::singularity::{Concept, Singularity};
use csm_core_lib::error::{MemoryError, Result};
use csm_memory::NamespaceState;
use tracing::warn;

/// Durable rows for one namespace, read and validated before any state exists.
pub(crate) struct NamespaceRows {
    pub(crate) concepts: Vec<Concept>,
    pub(crate) associations: Vec<(String, String, f32, u64)>,
}

/// Resident retention an ANN snapshot was taken under.
///
/// A snapshot only ever describes the concepts resident when it was written, so
/// the capacity is part of what makes it applicable: without it a full index
/// saved before the cap changed passed the revision and backend checks and was
/// restored into a capped namespace, reintroducing every pruned id (#1150).
pub(crate) fn snapshot_retention_fingerprint(
    config: &crate::singularity::SingularityConfig,
) -> String {
    match config.max_concepts {
        Some(cap) => format!(
            "max_concepts={cap}|max_associations={:?}",
            config.max_associations_per_concept
        ),
        None => csm_memory::index_envelope::RETENTION_FULL.to_string(),
    }
}

/// Whether a stored ANN snapshot describes the namespace it is being loaded into.
///
/// All three identities have to agree: the rows it was derived from (revision),
/// the index implementation that produced it (backend) and the concepts that were
/// resident (retention). A snapshot that fails any of them is rebuilt from rows
/// rather than applied over them.
pub(crate) fn snapshot_applies(
    envelope: &IndexSnapshotEnvelope,
    revision: u64,
    backend_fingerprint: &str,
    retention_fingerprint: &str,
) -> bool {
    envelope.namespace_revision == revision
        && envelope.backend_fingerprint == backend_fingerprint
        && envelope.retention_matches(retention_fingerprint)
}

/// Name the first identity a rejected snapshot failed, for the warning and the
/// stale-rebuild metric.
pub(crate) fn snapshot_rejection_reason(
    envelope: &IndexSnapshotEnvelope,
    revision: u64,
    retention_fingerprint: &str,
) -> &'static str {
    if envelope.namespace_revision != revision {
        "revision_mismatch"
    } else if !envelope.retention_matches(retention_fingerprint) {
        "retention_mismatch"
    } else {
        "backend_mismatch"
    }
}

impl ChaoticSemanticFramework {
    /// Read and validate every row of `ns` without touching live state.
    ///
    /// Returns `None` when persistence is disabled. A rejected row fails here,
    /// before the caller has anything to publish, so a load stays retryable.
    pub(crate) async fn read_namespace_rows(&self, ns: &str) -> Result<Option<NamespaceRows>> {
        let Some(persistence) = &self.persistence else {
            return Ok(None);
        };
        let concepts = persistence.load_all_concepts(ns).await?;
        for concept in &concepts {
            self.validate_concept(concept)?;
        }
        let associations = persistence.load_all_associations(ns).await?;
        Ok(Some(NamespaceRows {
            concepts,
            associations,
        }))
    }

    /// Build an unpublished namespace state from already validated rows.
    ///
    /// The candidate is a scratch [`Singularity`] carrying this framework's index
    /// configuration, so capacity limits, ANN insertion and eviction apply while
    /// the candidate is built instead of after it is published. An edge whose
    /// endpoint is not resident is dropped, so a capped load cannot leave a
    /// dangling association behind (#1150).
    pub(crate) async fn build_namespace_candidate(
        &self,
        ns: &str,
        rows: NamespaceRows,
    ) -> Result<NamespaceState> {
        let (config, cache_metrics) = {
            let sing = self.singularity.read().await;
            (sing.config.clone(), sing.cache_metrics.clone())
        };
        let mut scratch = Singularity::new_with_metrics(config, cache_metrics);
        scratch.ensure_namespace(ns)?;
        for concept in rows.concepts {
            scratch.inject(ns, concept)?;
        }

        for (from, to, strength, created_at) in rows.associations {
            let both_resident = scratch.get(ns, &from).is_some() && scratch.get(ns, &to).is_some();
            if !both_resident {
                warn!(
                    namespace = %ns,
                    from_id = %from,
                    to_id = %to,
                    "durable association skipped: endpoint is not resident"
                );
                continue;
            }
            let state = scratch.ensure_namespace(ns)?;
            state
                .associations
                .entry(from)
                .or_default()
                .insert(to, (strength, created_at));
        }

        scratch
            .namespaces
            .remove(ns)
            .ok_or_else(|| MemoryError::NotFound {
                entity: "Namespace".to_string(),
                id: ns.to_string(),
            })
    }

    /// Publish a fully built candidate as the resident state for `ns`.
    ///
    /// Replacing the whole namespace is the point: a partially injected namespace
    /// never becomes visible, and the text index is invalidated on the same
    /// success that publishes it, so no cache can answer for the old contents.
    pub(crate) async fn publish_namespace(&self, ns: &str, state: NamespaceState) {
        {
            let mut sing = self.singularity.write().await;
            sing.namespaces.insert(ns.to_string(), state);
            sing.invalidate_cache(ns);
        }
        self.invalidate_text_index(ns).await;
    }
}
