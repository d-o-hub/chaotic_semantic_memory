//! TTL (Time-To-Live) operations for Singularity.

use std::collections::{BTreeSet, HashMap, VecDeque};

use crate::singularity::{Concept, Singularity, unix_now_secs};
use crate::singularity_state::NamespaceState;
use csm_core_lib::hyperdim::{HVec10240, Hypervector};
use tracing::warn;

impl Default for Concept {
    fn default() -> Self {
        Self {
            id: String::new(),
            vector: HVec10240::zero(),
            metadata: HashMap::new(),
            created_at: 0,
            modified_at: 0,
            expires_at: None,
            canonical_concept_ids: Vec::new(),
        }
    }
}

/// Plan the concepts an expiration purge would remove, in sorted id order.
///
/// Read-only and caller-timestamped, so the in-memory purge and the
/// persistence-first framework purge share one traversal instead of scanning the
/// association graph until the set stops growing (#1152). With `cascading`, every
/// outgoing edge is followed once per reached source through a work queue and a
/// visited set, so a chain costs one pass over the reached sources. A target
/// absent from the namespace is skipped, so a dangling edge cannot inflate the
/// plan.
pub fn plan_expired_purge<H: Hypervector>(
    state: &NamespaceState<H>,
    now: u64,
    cascading: bool,
) -> Vec<String> {
    let mut expired: BTreeSet<String> = state
        .concepts
        .iter()
        .filter(|(_, concept)| concept.expires_at.is_some_and(|expires| expires <= now))
        .map(|(id, _)| id.clone())
        .collect();

    if cascading {
        let mut queue: VecDeque<String> = expired.iter().cloned().collect();
        while let Some(from_id) = queue.pop_front() {
            let Some(neighbors) = state.associations.get(&from_id) else {
                continue;
            };
            for to_id in neighbors.keys() {
                if state.concepts.contains_key(to_id) && expired.insert(to_id.clone()) {
                    queue.push_back(to_id.clone());
                }
            }
        }
    }

    expired.into_iter().collect()
}

impl<H: Hypervector + 'static> Singularity<H> {
    /// Purge all expired concepts from memory.
    ///
    /// Returns the number of concepts removed.
    pub fn purge_expired(&mut self, ns: &str) -> usize {
        self.purge_expired_cascading(ns, false)
    }

    /// Purge expired concepts, optionally cascading through associations.
    ///
    /// Counts the deletions that succeeded, so a failed removal is reported
    /// rather than folded into the total (see [`plan_expired_purge`]).
    pub fn purge_expired_cascading(&mut self, ns: &str, cascading: bool) -> usize {
        let now = unix_now_secs();
        let plan = match self.get_namespace(ns) {
            Some(state) => plan_expired_purge(state, now, cascading),
            None => Vec::new(),
        };

        let mut removed = 0;
        for id in plan {
            match self.delete(ns, &id) {
                Ok(()) => removed += 1,
                Err(error) => {
                    warn!(concept_id = %id, %error, "expired concept could not be removed");
                }
            }
        }
        // Unconditionally: a purge that removed nothing leaves the cache correct, so
        // the comparison that used to guard this bought nothing but a branch no test
        // could observe.
        self.invalidate_cache(ns);
        removed
    }

    /// Check if a concept is expired.
    pub fn is_expired(&self, ns: &str, id: &str) -> bool {
        let now = unix_now_secs();
        self.get(ns, id)
            .is_some_and(|c| c.expires_at.is_some_and(|exp| exp <= now))
    }

    /// Get all non-expired concept IDs.
    pub fn active_concept_ids(&self, ns: &str) -> Vec<String> {
        let now = unix_now_secs();
        self.get_namespace(ns)
            .map(|n| {
                n.concepts
                    .iter()
                    .filter(|(_, c)| c.expires_at.is_none_or(|exp| exp > now))
                    .map(|(id, _)| id.clone())
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;
    use crate::singularity::SingularityConfig;

    #[test]
    fn test_purge_expired() {
        let mut sing = Singularity::<HVec10240>::new(SingularityConfig::default());
        let now = unix_now_secs();

        let concept1 = Concept {
            id: "expired".to_string(),
            expires_at: Some(now - 100),
            ..Default::default()
        };

        let concept2 = Concept {
            id: "active".to_string(),
            expires_at: Some(now + 100),
            ..Default::default()
        };

        let concept3 = Concept {
            id: "no_exp".to_string(),
            expires_at: None,
            ..Default::default()
        };

        let ns = "_default";
        sing.inject("_default", concept1).unwrap();
        sing.inject("_default", concept2).unwrap();
        sing.inject("_default", concept3).unwrap();

        assert_eq!(sing.active_concept_ids(ns).len(), 2);

        let purged = sing.purge_expired("_default");
        assert_eq!(purged, 1);

        assert!(
            !sing
                .get_namespace(ns)
                .unwrap()
                .concepts
                .contains_key("expired")
        );
        assert!(
            sing.get_namespace(ns)
                .unwrap()
                .concepts
                .contains_key("active")
        );
        assert!(
            sing.get_namespace(ns)
                .unwrap()
                .concepts
                .contains_key("no_exp")
        );
    }

    #[test]
    fn test_is_expired() {
        let mut sing = Singularity::<HVec10240>::new(SingularityConfig::default());
        let now = unix_now_secs();

        let concept1 = Concept {
            id: "expired".to_string(),
            expires_at: Some(now - 100),
            ..Default::default()
        };

        let concept2 = Concept {
            id: "active".to_string(),
            expires_at: Some(now + 100),
            ..Default::default()
        };

        let concept3 = Concept {
            id: "no_exp".to_string(),
            expires_at: None,
            ..Default::default()
        };

        let concept4 = Concept {
            id: "just_expired".to_string(),
            expires_at: Some(now),
            ..Default::default()
        };

        let ns = "_default";
        sing.inject("_default", concept1).unwrap();
        sing.inject("_default", concept2).unwrap();
        sing.inject("_default", concept3).unwrap();
        sing.inject("_default", concept4).unwrap();

        assert!(sing.is_expired(ns, "expired"));
        assert!(!sing.is_expired(ns, "active"));
        assert!(!sing.is_expired(ns, "no_exp"));
        assert!(sing.is_expired(ns, "just_expired"));
        assert!(!sing.is_expired(ns, "nonexistent"));
    }

    #[test]
    fn test_active_concept_ids() {
        let mut sing = Singularity::<HVec10240>::new(SingularityConfig::default());
        let now = unix_now_secs();

        let concept1 = Concept {
            id: "expired".to_string(),
            expires_at: Some(now - 100),
            ..Default::default()
        };

        let concept2 = Concept {
            id: "active".to_string(),
            expires_at: Some(now + 100),
            ..Default::default()
        };

        let concept3 = Concept {
            id: "no_exp".to_string(),
            expires_at: None,
            ..Default::default()
        };

        let ns = "_default";
        sing.inject("_default", concept1).unwrap();
        sing.inject("_default", concept2).unwrap();
        sing.inject("_default", concept3).unwrap();

        let mut active = sing.active_concept_ids(ns);
        active.sort();

        let mut expected = vec!["active".to_string(), "no_exp".to_string()];
        expected.sort();

        assert_eq!(active, expected);
    }

    fn concept_at(id: &str, expires_at: Option<u64>) -> Concept {
        Concept {
            id: id.to_string(),
            expires_at,
            ..Default::default()
        }
    }

    fn expires_now() -> u64 {
        1_000
    }

    #[test]
    fn plan_covers_chains_cycles_and_diamonds_in_sorted_order() {
        let mut sing = Singularity::<HVec10240>::new(SingularityConfig::default());
        let ns = "plan_graph";
        for (id, expires) in [
            ("chain-root", Some(expires_now() - 1)),
            ("chain-1", None),
            ("chain-2", None),
            ("cycle-root", Some(expires_now())),
            ("cycle-1", None),
            ("cycle-2", None),
            ("diamond-root", Some(expires_now() - 5)),
            ("diamond-left", None),
            ("diamond-right", None),
            ("diamond-sink", None),
        ] {
            sing.inject(ns, concept_at(id, expires)).unwrap();
        }
        for (from, to) in [
            ("chain-root", "chain-1"),
            ("chain-1", "chain-2"),
            ("cycle-root", "cycle-1"),
            ("cycle-1", "cycle-2"),
            ("cycle-2", "cycle-1"),
            ("diamond-root", "diamond-left"),
            ("diamond-root", "diamond-right"),
            ("diamond-left", "diamond-sink"),
            ("diamond-right", "diamond-sink"),
        ] {
            sing.associate(ns, from, to, 0.5).unwrap();
        }

        let plan = plan_expired_purge(sing.get_namespace(ns).unwrap(), expires_now(), true);
        assert_eq!(
            plan,
            vec![
                "chain-1".to_string(),
                "chain-2".to_string(),
                "chain-root".to_string(),
                "cycle-1".to_string(),
                "cycle-2".to_string(),
                "cycle-root".to_string(),
                "diamond-left".to_string(),
                "diamond-right".to_string(),
                "diamond-root".to_string(),
                "diamond-sink".to_string(),
            ],
            "every reached concept appears exactly once, sorted"
        );
    }

    #[test]
    fn plan_skips_missing_targets_and_expiry_is_inclusive_without_cascade() {
        let mut sing = Singularity::<HVec10240>::new(SingularityConfig::default());
        let ns = "plan_edges";
        sing.inject(ns, concept_at("expired", Some(expires_now())))
            .unwrap();
        sing.inject(ns, concept_at("active", Some(expires_now() + 1)))
            .unwrap();
        sing.inject(ns, concept_at("never", None)).unwrap();
        sing.associate(ns, "expired", "active", 0.5).unwrap();
        sing.associate(ns, "expired", "never", 0.5).unwrap();
        {
            let state = sing.ensure_namespace(ns).unwrap();
            state
                .associations
                .entry("expired".to_string())
                .or_default()
                .insert("ghost".to_string(), (0.5, 0));
        }

        let state = sing.get_namespace(ns).unwrap();
        assert_eq!(
            plan_expired_purge(state, expires_now(), false),
            vec!["expired".to_string()],
            "without cascade only the expired, present concept is planned"
        );
        assert_eq!(
            plan_expired_purge(state, expires_now(), true),
            vec![
                "active".to_string(),
                "expired".to_string(),
                "never".to_string()
            ],
            "a dangling edge is skipped instead of inflating the plan"
        );
    }

    #[test]
    fn purge_counts_only_concepts_it_actually_removed() {
        let mut sing = Singularity::<HVec10240>::new(SingularityConfig::default());
        let ns = "purge_count";
        sing.inject(ns, concept_at("expired", Some(expires_now() - 10)))
            .unwrap();
        sing.inject(ns, concept_at("cascade", None)).unwrap();
        sing.inject(ns, concept_at("untouched", None)).unwrap();
        sing.associate(ns, "expired", "cascade", 0.5).unwrap();
        {
            let state = sing.ensure_namespace(ns).unwrap();
            state
                .associations
                .entry("expired".to_string())
                .or_default()
                .insert("ghost".to_string(), (0.5, 0));
        }

        assert_eq!(
            sing.purge_expired_cascading(ns, true),
            2,
            "the expired concept and its reachable dependent are counted; the \
             dangling target is not"
        );
        assert_eq!(sing.len(ns), 1);
        assert!(sing.get(ns, "untouched").is_some());
        assert_eq!(
            sing.purge_expired_cascading(ns, true),
            0,
            "nothing expires, so nothing is counted"
        );
        assert_eq!(sing.purge_expired_cascading("absent", true), 0);
    }
}
