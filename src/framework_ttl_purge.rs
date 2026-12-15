//! Persistence-first expiration purging for framework namespaces.

use crate::framework::ChaoticSemanticFramework;
use crate::framework_events_ce::ChaoticEvent;
use crate::singularity::unix_now_secs;
use csm_core_lib::error::{MemoryError, Result};
use csm_memory::singularity_ttl::plan_expired_purge;
use tracing::instrument;

impl ChaoticSemanticFramework {
    /// Purge all expired concepts. Returns the count of concepts removed.
    #[instrument(err, skip(self))]
    pub async fn purge_expired(&self) -> Result<usize> {
        let result = self.purge_expired_inner().await;
        #[cfg(feature = "prometheus")]
        {
            let (outcome, concepts) = match &result {
                Ok(count) => ("success", *count),
                Err(_) => ("failure", 0),
            };
            crate::observability::prom::record_ttl_purge(outcome, concepts);
        }
        result
    }

    async fn purge_expired_inner(&self) -> Result<usize> {
        let start = crate::clock::Clock::now();

        let _mutation = self.mutation_coordinator.lock().await;
        let ns = self.namespace().await;
        let now = unix_now_secs();
        let cascading = self.config.ttl_config.cascading_purge;
        // One read-only plan, sorted, shared with the in-memory purge (#1152).
        let plan = {
            let sing = self.singularity.read().await;
            let plan = sing
                .get_namespace(&ns)
                .map(|state| plan_expired_purge(state, now, cascading));
            drop(sing);
            plan
        };
        let Some(to_remove) = plan else {
            return Ok(0);
        };
        if to_remove.is_empty() {
            return Ok(0);
        }

        if let Some(persistence) = &self.persistence {
            persistence.delete_concepts(&ns, &to_remove).await?;
        }
        let (removed, apply_error) = {
            let mut sing = self.singularity.write().await;
            let mut removed = 0;
            let mut apply_error = None;
            for id in &to_remove {
                match sing.delete(&ns, id) {
                    Ok(()) => removed += 1,
                    Err(error) => {
                        apply_error = Some(error);
                        break;
                    }
                }
            }
            (removed, apply_error)
        };
        if let Some(error) = apply_error {
            if self.persistence.is_some() {
                if let Err(reload) = self.reload_namespace_from_rows(&ns).await {
                    return Err(MemoryError::database(format!(
                        "post-commit expiration purge failed ({error}); namespace reconciliation failed ({reload})"
                    )));
                }
                return Err(MemoryError::database(format!(
                    "post-commit expiration purge failed ({error}); namespace was reloaded from durable rows"
                )));
            }
            return Err(error);
        }
        self.invalidate_text_index(&ns).await;
        let count = removed;
        drop(_mutation);

        let duration_ms = start.elapsed_ms();
        self.emit_chaotic_event(ChaoticEvent::MemoryConsolidated {
            episode_count: count,
            duration_ms,
        })
        .await;
        Ok(count)
    }
}
