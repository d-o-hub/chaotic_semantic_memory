#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Unit cases for the ANN snapshot decision: which identities a stored snapshot
//! must share with the namespace it is loaded into.

#[test]
fn the_retention_fingerprint_names_the_capacity_it_describes() {
    use crate::framework_namespace_load::snapshot_retention_fingerprint;
    use crate::singularity::SingularityConfig;

    assert_eq!(
        snapshot_retention_fingerprint(&SingularityConfig::default()),
        csm_memory::index_envelope::RETENTION_FULL,
        "an uncapped handle must describe itself as a full index"
    );
    assert_eq!(
        snapshot_retention_fingerprint(&SingularityConfig {
            max_concepts: Some(2),
            ..SingularityConfig::default()
        }),
        "max_concepts=2|max_associations=None"
    );
    assert_eq!(
        snapshot_retention_fingerprint(&SingularityConfig {
            max_concepts: Some(2),
            max_associations_per_concept: Some(4),
            ..SingularityConfig::default()
        }),
        "max_concepts=2|max_associations=Some(4)",
        "the association cap changes which edges are resident too"
    );
}

#[test]
fn a_snapshot_applies_only_when_revision_backend_and_retention_agree() {
    use crate::framework_namespace_load::{snapshot_applies, snapshot_rejection_reason};
    use crate::index_envelope::IndexSnapshotEnvelope;

    let envelope =
        IndexSnapshotEnvelope::new(7, "bruteforce", vec![1]).with_retention("max_concepts=2");

    assert!(snapshot_applies(
        &envelope,
        7,
        "bruteforce",
        "max_concepts=2"
    ));
    assert!(
        !snapshot_applies(&envelope, 8, "bruteforce", "max_concepts=2"),
        "a snapshot from another revision is stale"
    );
    assert!(
        !snapshot_applies(&envelope, 7, "hnsw", "max_concepts=2"),
        "a snapshot from another index backend is incompatible"
    );
    assert!(
        !snapshot_applies(
            &envelope,
            7,
            "bruteforce",
            csm_memory::index_envelope::RETENTION_FULL
        ),
        "a capped snapshot must not be applied to a full index"
    );

    assert_eq!(
        snapshot_rejection_reason(&envelope, 8, "max_concepts=2"),
        "revision_mismatch"
    );
    assert_eq!(
        snapshot_rejection_reason(&envelope, 7, csm_memory::index_envelope::RETENTION_FULL),
        "retention_mismatch"
    );
    assert_eq!(
        snapshot_rejection_reason(&envelope, 7, "max_concepts=2"),
        "backend_mismatch",
        "a matching revision and retention leaves the backend as the named cause"
    );
}
