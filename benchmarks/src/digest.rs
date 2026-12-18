//! Stable content digests for benchmark artifacts (ADR-0108).
//!
//! FNV-1a 64-bit: stable across Rust versions and platforms, dependency-free, and
//! honest about what it is — a **difference detector**, not a cryptographic
//! commitment. The question a digest answers here is "did these two runs see the
//! same input", not "can this input be forged". `crates/csm-core-lib/src/encoder.rs`
//! makes the same trade for the same reason (`DefaultHasher` is explicitly unstable
//! across Rust versions, which would make a recorded digest meaningless next release).

use crate::types::QueryCase;
use anyhow::{Context, Result};
use std::{collections::BTreeSet, fs, path::Path};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

/// FNV-1a 64-bit over raw bytes.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

/// The digest as 16 lowercase hex characters, so it differs only when the hash does.
pub fn fnv1a_hex(bytes: &[u8]) -> String {
    format!("{:016x}", fnv1a(bytes))
}

/// Digest of a file's bytes; the path is named in the error, never swallowed.
pub fn file_digest(path: &Path) -> Result<String> {
    let bytes = fs::read(path).with_context(|| format!("digest {}", path.display()))?;
    Ok(fnv1a_hex(&bytes))
}

/// Digest of the gold labels, not of the file that carries them.
///
/// The tuples are `(query_id, sorted unique gold ids, should_abstain)` in file order, so a
/// whitespace-only or key-reordering edit to `queries.jsonl` cannot invalidate a comparison,
/// while a changed label must. Order is preserved deliberately: two datasets with the same
/// labels in a different order are different datasets, and a paired comparison depends on
/// the rows being the ones the run saw.
pub fn gold_labels_digest(queries: &[QueryCase]) -> String {
    let mut canonical = String::new();
    for query in queries {
        let gold: BTreeSet<&str> = query.gold_evidence_ids.iter().map(String::as_str).collect();
        canonical.push_str(&query.query_id);
        canonical.push('\u{1f}');
        canonical.push_str(&query.session_id);
        canonical.push('\u{1f}');
        for id in gold {
            canonical.push_str(id);
            canonical.push('\u{1e}');
        }
        canonical.push('\u{1f}');
        canonical.push(if query.should_abstain { '1' } else { '0' });
        canonical.push('\n');
    }
    fnv1a_hex(canonical.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::TaskType;

    fn query(id: &str, gold: &[&str], abstain: bool) -> QueryCase {
        QueryCase {
            query_id: id.to_string(),
            session_id: "s1".to_string(),
            task_type: TaskType::Recall,
            query: "q".to_string(),
            gold_evidence_ids: gold.iter().map(|g| (*g).to_string()).collect(),
            expected_answer: None,
            should_abstain: abstain,
        }
    }

    #[test]
    fn fnv1a_is_the_documented_vector() {
        // Canonical FNV-1a 64 test vectors: the empty string and "a".
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a_hex(b"a").len(), 16);
    }

    #[test]
    fn gold_digest_ignores_label_order_but_not_label_content() {
        let a = vec![query("q1", &["m1", "m2"], false)];
        let reordered = vec![query("q1", &["m2", "m1"], false)];
        let changed = vec![query("q1", &["m1", "m3"], false)];
        assert_eq!(
            gold_labels_digest(&a),
            gold_labels_digest(&reordered),
            "gold id order inside one case is not semantic"
        );
        assert_ne!(gold_labels_digest(&a), gold_labels_digest(&changed));
    }

    #[test]
    fn gold_digest_notices_row_order_and_abstain_flips() {
        let forward = vec![query("q1", &["m1"], false), query("q2", &["m2"], false)];
        let reversed = vec![query("q2", &["m2"], false), query("q1", &["m1"], false)];
        let flipped = vec![query("q1", &["m1"], true), query("q2", &["m2"], false)];
        assert_ne!(gold_labels_digest(&forward), gold_labels_digest(&reversed));
        assert_ne!(gold_labels_digest(&forward), gold_labels_digest(&flipped));
    }

    #[test]
    fn duplicate_gold_ids_do_not_change_the_digest() {
        let once = vec![query("q1", &["m1", "m2"], false)];
        let twice = vec![query("q1", &["m1", "m1", "m2"], false)];
        assert_eq!(gold_labels_digest(&once), gold_labels_digest(&twice));
    }

    #[test]
    fn file_digest_names_a_missing_path() {
        let err = file_digest(Path::new("/nonexistent/sessions.jsonl")).unwrap_err();
        let text = format!("{err}");
        assert!(
            text.contains("sessions.jsonl"),
            "error should name the path: {text}"
        );
    }
}
