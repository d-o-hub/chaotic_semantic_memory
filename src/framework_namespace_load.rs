//! Shared namespace loading: staged construction and publication.
//!
//! Every path that turns durable rows into in-memory state — a direct open
//! (`load_replace`), a lazy load (`ensure_namespace_loaded`) and a reconciliation
//! (`reload_namespace_from_rows`) — goes through this module, so all three
//! validate the same rows and publish a complete candidate or nothing at all
//! (#1149).

use crate::framework::ChaoticSemanticFramework;
use crate::singularity::{Concept, Singularity};
use csm_core_lib::error::{MemoryError, Result};
use csm_memory::NamespaceState;
use tracing::warn;

/// Durable rows for one namespace, read and validated before any state exists.
pub(crate) struct NamespaceRows {
    pub(crate) concepts: Vec<Concept>,
    pub(crate) associations: Vec<(String, String, f32, u64)>,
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

        let mut dropped_edges = 0_usize;
        for (from, to, strength, created_at) in rows.associations {
            let both_resident = scratch.get(ns, &from).is_some() && scratch.get(ns, &to).is_some();
            if !both_resident {
                dropped_edges += 1;
                continue;
            }
            let state = scratch.ensure_namespace(ns)?;
            state
                .associations
                .entry(from)
                .or_default()
                .insert(to, (strength, created_at));
        }
        if dropped_edges > 0 {
            warn!(
                namespace = %ns,
                dropped_edges,
                "durable associations whose endpoint is not resident were dropped"
            );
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
